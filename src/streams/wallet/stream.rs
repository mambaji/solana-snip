use anyhow::Result;
use backoff::future::retry;
use backoff::ExponentialBackoff;
use dashmap::DashMap;
use futures_util::SinkExt;
use futures_util::StreamExt;
use log::{debug, error, info, warn};
use solana_sdk::pubkey::Pubkey;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, RwLock};
use tonic::transport::ClientTlsConfig;
use yellowstone_grpc_client::GeyserGrpcClient;
use yellowstone_grpc_proto::geyser::{
    SubscribeRequest, SubscribeRequestFilterTransactions, SubscribeRequestPing,
};
use yellowstone_grpc_proto::prelude::{subscribe_update::UpdateOneof, CommitmentLevel};

use super::{WalletStreamMetrics, WalletTransactionEvent};
use crate::config::StreamShyftConfig;
use crate::constant::accounts::PUMPFUN;
use crate::processors::TransactionProcessor;
use crate::strategy::optimized_trading_strategy::OptimizedTradingStrategy;

pub struct WalletTransactionStream {
    config: StreamShyftConfig,
    wallet_address: Pubkey,
    monitored_mints: Arc<DashMap<Pubkey, Arc<OptimizedTradingStrategy>>>,
    metrics: Arc<RwLock<WalletStreamMetrics>>,
    zero_attempts: Arc<Mutex<bool>>,
}

impl WalletTransactionStream {
    pub fn new(config: StreamShyftConfig, wallet_address: Pubkey) -> Self {
        Self {
            config,
            wallet_address,
            monitored_mints: Arc::new(DashMap::new()),
            metrics: Arc::new(RwLock::new(WalletStreamMetrics::default())),
            zero_attempts: Arc::new(Mutex::new(true)),
        }
    }

    /// 注册要监控的mint
    pub async fn register_mint(&self, mint: Pubkey, strategy: Arc<OptimizedTradingStrategy>) {
        self.monitored_mints.insert(mint, strategy);
        info!("🎯 注册钱包交易监控mint: {}", mint);
    }

    /// 取消注册mint
    pub async fn unregister_mint(&self, mint: &Pubkey) {
        if self.monitored_mints.remove(mint).is_some() {
            info!("🗑️  取消钱包交易监控mint: {}", mint);
        }
    }

    /// 获取监控指标
    pub async fn get_metrics(&self) -> WalletStreamMetrics {
        self.metrics.read().await.clone()
    }

    /// 启动钱包交易监控流
    pub async fn start_streaming<F>(&self, callback: F) -> Result<()>
    where
        F: Fn(WalletTransactionEvent) -> Result<()> + Send + Sync + 'static,
    {
        info!("🚀 启动钱包交易监控流，监控地址: {}", self.wallet_address);

        let callback = Arc::new(callback);
        let config = self.config.clone();
        let wallet_address = self.wallet_address;
        let monitored_mints = Arc::clone(&self.monitored_mints);

        retry(ExponentialBackoff::default(), || {
            let config = config.clone();
            let metrics = Arc::clone(&self.metrics);
            let zero_attempts = Arc::clone(&self.zero_attempts);
            let callback = Arc::clone(&callback);
            let monitored_mints = Arc::clone(&monitored_mints);
            let wallet_address = wallet_address;

            async move {
                let mut zero_attempts = zero_attempts.lock().await;
                if *zero_attempts {
                    *zero_attempts = false;
                } else {
                    info!("重连钱包交易监控服务器");
                }
                drop(zero_attempts);

                // 创建新的客户端连接
                let mut client = {
                    // 更新连接指标
                    {
                        let mut metrics = metrics.write().await;
                        metrics.reconnection_attempts += 1;
                        metrics.last_connection_time = Some(Instant::now());
                    }
                    connect_wallet_client(&config)
                        .await
                        .map_err(backoff::Error::transient)?
                };
                info!("✅ 钱包交易监控连接成功");

                let request = build_wallet_subscribe_request(&config, wallet_address)
                    .map_err(backoff::Error::Permanent)?;

                wallet_geyser_subscribe(
                    &mut client,
                    request,
                    metrics,
                    callback,
                    monitored_mints,
                    wallet_address,
                )
                .await
                .map_err(backoff::Error::transient)?;

                Ok::<(), backoff::Error<anyhow::Error>>(())
            }
        })
        .await
        .map_err(Into::into)
    }
}

/// 连接到钱包监控的gRPC客户端
async fn connect_wallet_client(
    config: &StreamShyftConfig,
) -> Result<GeyserGrpcClient<impl yellowstone_grpc_client::Interceptor>> {
    GeyserGrpcClient::build_from_shared(config.endpoint.clone())?
        .x_token(Some(config.x_token.clone()))?
        .connect_timeout(Duration::from_secs(config.timeout_seconds))
        .timeout(Duration::from_secs(config.timeout_seconds))
        .tls_config(ClientTlsConfig::new().with_native_roots())?
        .max_decoding_message_size(1024 * 1024 * 1024) // 1GB max
        .connect()
        .await
        .map_err(Into::into)
}

/// 构建钱包交易订阅请求
fn build_wallet_subscribe_request(
    config: &StreamShyftConfig,
    wallet_address: Pubkey,
) -> Result<SubscribeRequest> {
    let mut transactions = HashMap::new();

    transactions.insert(
        "client".to_owned(),
        SubscribeRequestFilterTransactions {
            vote: Some(false),
            failed: Some(false), // 只监听成功的交易
            signature: None,
            // 关键：监听包含钱包地址的所有交易
            account_include: vec![wallet_address.to_string()],
            account_exclude: vec![],
            account_required: vec![PUMPFUN.to_string()],
        },
    );

    let commitment = match config.commitment_level.as_str() {
        "processed" => CommitmentLevel::Processed,
        "confirmed" => CommitmentLevel::Confirmed,
        "finalized" => CommitmentLevel::Finalized,
        _ => CommitmentLevel::Confirmed,
    };

    Ok(SubscribeRequest {
        accounts: HashMap::default(),
        slots: HashMap::default(),
        transactions,
        transactions_status: HashMap::default(),
        blocks: HashMap::default(),
        blocks_meta: HashMap::default(),
        entry: HashMap::default(),
        commitment: Some(commitment as i32),
        accounts_data_slice: Vec::default(),
        ping: None,
        from_slot: None,
    })
}

/// 钱包交易监控的gRPC订阅处理
async fn wallet_geyser_subscribe<F>(
    client: &mut yellowstone_grpc_client::GeyserGrpcClient<
        impl yellowstone_grpc_client::Interceptor,
    >,
    request: SubscribeRequest,
    metrics: Arc<RwLock<WalletStreamMetrics>>,
    callback: Arc<F>,
    monitored_mints: Arc<DashMap<Pubkey, Arc<OptimizedTradingStrategy>>>,
    wallet_address: Pubkey,
) -> Result<()>
where
    F: Fn(WalletTransactionEvent) -> Result<()> + Send + Sync,
{
    let processor = TransactionProcessor::new()?;
    let (mut subscribe_tx, mut stream) = client.subscribe_with_request(Some(request)).await?;
    info!("✅ 钱包交易监控流已开启，等待交易...");

    while let Some(message) = stream.next().await {
        match message {
            Ok(msg) => match msg.update_oneof {
                Some(UpdateOneof::Transaction(update)) => {
                    if let Some(txn_info) = update.transaction {
                        let signature = if !txn_info.signature.is_empty() {
                            bs58::encode(&txn_info.signature).into_string()
                        } else {
                            "unknown".to_string()
                        };

                        debug!("📦 收到钱包交易: {} (Slot: {})", signature, update.slot);

                        // 更新处理指标
                        {
                            let mut metrics = metrics.write().await;
                            metrics.wallet_transactions_processed += 1;

                            if metrics.wallet_transactions_processed % 100 == 0 {
                                info!(
                                    "📊 钱包交易已处理 {} 笔，监控中的 {} 笔",
                                    metrics.wallet_transactions_processed,
                                    metrics.monitored_transactions_found
                                );
                            }
                        }

                        // 使用扩展的处理器解析钱包交易
                        if let Some(wallet_event) = processor
                            .process_wallet_transaction(
                                &txn_info,
                                update.slot,
                                &monitored_mints,
                                wallet_address,
                            )
                            .await
                        {
                            info!(
                                "💫 监控到相关交易 | {} | {} | Slot: {}",
                                match wallet_event.instruction_type {
                                    super::WalletInstructionType::Buy => "BUY",
                                    super::WalletInstructionType::Sell => "SELL",
                                    super::WalletInstructionType::Unknown => "UNKNOWN",
                                },
                                wallet_event.mint,
                                wallet_event.slot
                            );

                            info!(
                                "   SOL变化: {} lamports, Token变化: {}",
                                wallet_event.sol_change, wallet_event.token_change
                            );

                            // 更新监控指标
                            {
                                let mut metrics = metrics.write().await;
                                metrics.monitored_transactions_found += 1;
                            }

                            // 调用回调函数
                            if let Err(e) = callback(wallet_event) {
                                warn!("钱包交易回调错误: {}", e);
                            }
                        }
                    }
                }
                Some(UpdateOneof::Ping(_)) => {
                    // 响应ping
                    if let Err(e) = subscribe_tx
                        .send(SubscribeRequest {
                            ping: Some(SubscribeRequestPing { id: 1 }),
                            ..Default::default()
                        })
                        .await
                    {
                        error!("发送pong失败: {}", e);
                    }
                }
                Some(UpdateOneof::Pong(_)) => {
                    debug!("收到服务器pong");
                }
                None => {
                    error!("消息中未找到更新");
                    break;
                }
                _ => {
                    debug!("收到其他类型的更新");
                }
            },
            Err(error) => {
                error!("钱包监控流错误: {:?}", error);

                // 更新错误指标
                {
                    let mut metrics = metrics.write().await;
                    metrics.connection_errors += 1;
                }

                return Err(anyhow::anyhow!("钱包监控流错误: {:?}", error));
            }
        }
    }

    info!("钱包监控流关闭");
    Ok(())
}
