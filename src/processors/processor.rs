use anyhow::Result;
use dashmap::DashMap;
use log::{info, debug, warn};
use serde::{Deserialize, Serialize};
use solana_sdk::pubkey::Pubkey;
use std::sync::Arc;
use yellowstone_grpc_proto::geyser::SubscribeUpdateTransactionInfo;

use crate::idl::IdlTransactionProcessor;
use crate::strategy::optimized_trading_strategy::OptimizedTradingStrategy;
use crate::streams::wallet::{WalletTransactionEvent, WalletInstructionType};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum TransactionType {
    TokenCreation,
    Buy,
    Sell,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenEvent {
    pub signature: String,
    pub slot: u64,
    pub mint: Option<String>,
    pub transaction_type: TransactionType,
    pub detection_method: String,
    pub program_logs: Vec<String>,
    pub account_keys: Vec<String>,
    pub sol_amount: Option<u64>,
    pub token_amount: Option<u64>,
    /// 创建者/交易者钱包地址
    pub creator_wallet: Option<String>,
    /// 交易时间戳
    pub timestamp: Option<i64>,
    /// 完整的原始事件数据
    pub raw_data: Option<serde_json::Value>,
    /// 区块高度，用于区块对齐检查
    pub block_height: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct TransactionProcessor {
    pub idl_processor: Option<IdlTransactionProcessor>,
}

impl TransactionProcessor {
    pub fn new() -> Result<Self> {
        // 尝试创建IDL处理器
        let idl_processor = match IdlTransactionProcessor::new() {
            Ok(processor) => {
                info!("✅ IDL处理器初始化成功，将使用IDL解析方式");
                Some(processor)
            }
            Err(e) => {
                info!("⚠️  IDL处理器初始化失败，将使用传统解析方式: {}", e);
                None
            }
        };

        Ok(Self {
            idl_processor,
        })
    }

    /// Process a transaction and detect token events using IDL
    pub async fn process_transaction(
        &self,
        txn_info: &SubscribeUpdateTransactionInfo,
        slot: u64,
    ) -> Option<TokenEvent> {
        // 使用IDL解析
        if let Some(ref idl_processor) = self.idl_processor {
            return idl_processor.process_transaction_with_idl(txn_info, slot).await;
        }

        None
    }

    /// 专门解析钱包相关的交易
    pub async fn process_wallet_transaction(
        &self,
        txn_info: &SubscribeUpdateTransactionInfo,
        slot: u64,
        monitored_mints: &DashMap<Pubkey, Arc<OptimizedTradingStrategy>>,
    ) -> Option<WalletTransactionEvent> {
        // 首先解析基础的TokenEvent
        let base_event = self.process_transaction(txn_info, slot).await?;
        
        // 检查是否涉及监控中的mint
        let mint_pubkey = match &base_event.mint {
            Some(mint_str) => {
                match mint_str.parse::<Pubkey>() {
                    Ok(pk) => pk,
                    Err(_) => {
                        warn!("解析mint地址失败: {}", mint_str);
                        return None;
                    }
                }
            }
            None => return None,
        };

        // 检查这个mint是否在监控列表中
        if !monitored_mints.contains_key(&mint_pubkey) {
            debug!("交易涉及的mint不在监控列表中: {}", mint_pubkey);
            return None;
        }

        debug!("发现监控中的mint交易: {}", mint_pubkey);

        // 解析钱包交易的详细信息
        self.parse_wallet_transaction_details(txn_info, slot, mint_pubkey, &base_event).await
    }

    /// 解析钱包交易的详细信息
    async fn parse_wallet_transaction_details(
        &self,
        txn_info: &SubscribeUpdateTransactionInfo,
        slot: u64,
        mint: Pubkey,
        base_event: &TokenEvent,
    ) -> Option<WalletTransactionEvent> {
        let meta = txn_info.meta.as_ref()?;
        let transaction = txn_info.transaction.as_ref()?;
        let message = transaction.message.as_ref()?;

        // 构建账户密钥列表
        let mut account_keys: Vec<Pubkey> = message.account_keys.iter()
            .map(|key| Pubkey::new_from_array(key.clone().try_into().unwrap_or_default()))
            .collect();
            
        // 添加加载的地址
        account_keys.extend(meta.loaded_writable_addresses.iter()
            .map(|key| Pubkey::new_from_array(key.clone().try_into().unwrap_or_default())));
        account_keys.extend(meta.loaded_readonly_addresses.iter()
            .map(|key| Pubkey::new_from_array(key.clone().try_into().unwrap_or_default())));

        // 解析SOL余额变化 - 这里简化处理，假设第一个账户是交易发起者
        let (sol_change, sol_balance_before, sol_balance_after) = 
            self.parse_sol_balance_changes(meta, &account_keys)?;

        // 解析Token余额变化
        let (token_change, token_balance_before, token_balance_after) = 
            self.parse_token_balance_changes(meta, &mint)?;

        // 根据token数量变化判断交易类型
        let instruction_type = if token_change > 0 {
            WalletInstructionType::Buy   // 获得token = 买入
        } else if token_change < 0 {
            WalletInstructionType::Sell  // 失去token = 卖出
        } else {
            WalletInstructionType::Unknown
        };

        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        Some(WalletTransactionEvent {
            signature: base_event.signature.clone(),
            slot,
            mint,
            timestamp: Some(timestamp),
            instruction_type,
            sol_change,
            token_change,
            sol_balance_before,
            sol_balance_after,
            token_balance_before,
            token_balance_after,
        })
    }

    /// 解析SOL余额变化
    fn parse_sol_balance_changes(
        &self,
        meta: &yellowstone_grpc_proto::prelude::TransactionStatusMeta,
        account_keys: &[Pubkey],
    ) -> Option<(i64, u64, u64)> {
        // 简化处理：假设第一个账户是交易发起者
        if account_keys.is_empty() || meta.pre_balances.is_empty() || meta.post_balances.is_empty() {
            return None;
        }

        let pre_balance = *meta.pre_balances.get(0)? as u64;
        let post_balance = *meta.post_balances.get(0)? as u64;
        
        let change = post_balance as i64 - pre_balance as i64;
        
        Some((change, pre_balance, post_balance))
    }

    /// 解析Token余额变化
    fn parse_token_balance_changes(
        &self,
        meta: &yellowstone_grpc_proto::prelude::TransactionStatusMeta,
        mint: &Pubkey,
    ) -> Option<(i64, u64, u64)> {
        let mint_str = mint.to_string();
        
        // 从pre_token_balances和post_token_balances中找到对应的token账户
        let pre_token = meta.pre_token_balances.iter()
            .find(|balance| balance.mint == mint_str)?;
            
        let post_token = meta.post_token_balances.iter()
            .find(|balance| balance.mint == mint_str)?;
        
        let pre_amount = pre_token.ui_token_amount.as_ref()?
            .amount.parse::<u64>().ok()?;
        let post_amount = post_token.ui_token_amount.as_ref()?
            .amount.parse::<u64>().ok()?;
        
        let change = post_amount as i64 - pre_amount as i64;
        
        Some((change, pre_amount, post_amount))
    }
}

impl Default for TransactionProcessor {
    fn default() -> Self {
        Self::new().expect("Failed to create TransactionProcessor")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_processor_creation() {
        let processor = TransactionProcessor::new();
        assert!(processor.is_ok());
    }
}