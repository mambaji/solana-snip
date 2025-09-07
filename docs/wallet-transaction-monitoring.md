# 钱包交易监控技术方案

## 概述

基于Shyft gRPC "All Transactions of an address"接口，设计一个钱包交易监控系统，用于实时跟踪策略执行的交易状态，并向交易策略推送准确的交易结果。

## 设计原则

1. **最大化复用现有架构** - 基于现有的`ShyftStream`、`TransactionProcessor`等组件
2. **基于mint注册** - 注册要监控的token mint地址，而非具体交易
3. **简化推送数据** - 只推送必要的交易状态和数量变化信息
4. **保持架构一致性** - 遵循现有代码风格和模式

## 架构设计

### 1. 核心组件

#### 1.1 WalletTransactionStream
继承`ShyftStream`的架构模式，专门监控钱包地址相关的交易。

```rust
pub struct WalletTransactionStream {
    config: StreamShyftConfig,
    wallet_address: Pubkey,
    monitored_mints: Arc<DashMap<Pubkey, Arc<OptimizedTradingStrategy>>>,
    metrics: Arc<RwLock<WalletStreamMetrics>>,
    zero_attempts: Arc<Mutex<bool>>,
}

#[derive(Debug, Clone)]
pub struct WalletStreamMetrics {
    pub wallet_transactions_processed: u64,
    pub monitored_transactions_found: u64,
    pub connection_errors: u64,
    pub reconnection_attempts: u64,
    pub last_connection_time: Option<Instant>,
}
```

**核心功能**:
- 复用`ShyftStream`的gRPC连接管理和重连逻辑
- 维护监控的mint列表
- 提供钱包专用的订阅请求构建

#### 1.2 WalletTransactionEvent
扩展现有事件结构，支持钱包交易信息。

```rust
#[derive(Debug, Clone)]
pub struct WalletTransactionEvent {
    // 基础信息
    pub signature: String,
    pub slot: u64,
    pub mint: Pubkey,
    pub timestamp: Option<i64>,
    
    // 交易指令类型
    pub instruction_type: WalletInstructionType,
    
    // 数量变化
    pub sol_change: i64,        // 正数为收入，负数为支出
    pub token_change: i64,      // 正数为获得，负数为失去
    
    // 交易前后余额
    pub sol_balance_before: u64,
    pub sol_balance_after: u64,
    pub token_balance_before: u64,
    pub token_balance_after: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WalletInstructionType {
    Buy,    // 买入指令（SOL -> Token）
    Sell,   // 卖出指令（Token -> SOL）
    Unknown,
}
```

#### 1.3 扩展TransactionProcessor
扩展现有的`TransactionProcessor`，添加钱包交易解析能力。

```rust
impl TransactionProcessor {
    /// 专门解析钱包相关的交易
    pub async fn process_wallet_transaction(
        &self,
        txn_info: &SubscribeUpdateTransactionInfo,
        slot: u64,
        wallet_address: &Pubkey,
        monitored_mints: &DashMap<Pubkey, Arc<OptimizedTradingStrategy>>,
    ) -> Option<WalletTransactionEvent>
    
    /// 解析钱包交易的详细信息
    async fn parse_wallet_transaction_details(
        &self,
        txn_info: &SubscribeUpdateTransactionInfo,
        slot: u64,
        wallet_address: &Pubkey,
        mint: &Pubkey,
        base_event: &TokenEvent,
    ) -> Option<WalletTransactionEvent>
}
```

### 2. 集成点

#### 2.1 策略管理器集成
在`OptimizedStrategyManager`中集成钱包监控：

```rust
impl OptimizedStrategyManager {
    // 新增字段
    wallet_transaction_stream: Option<Arc<WalletTransactionStream>>,
    
    /// 创建时可选启用钱包监控
    pub fn new_with_wallet_monitoring(
        executor_manager: Option<Arc<OptimizedExecutorManager>>,
        default_config: Option<StrategyConfig>,
        max_concurrent_strategies: Option<usize>,
        token_filter: OptimizedTokenFilter,
        compute_budget_manager: Option<Arc<DynamicComputeBudgetManager>>,
        wallet_address: Option<Pubkey>, // 新增参数
    ) -> Arc<Self>
    
    /// 注册mint监控
    pub async fn register_mint_for_monitoring(&self, mint: Pubkey, strategy: Arc<OptimizedTradingStrategy>)
    
    /// 取消mint监控
    pub async fn unregister_mint_monitoring(&self, mint: &Pubkey)
    
    /// 处理钱包交易事件
    async fn handle_wallet_transaction_event(&self, event: WalletTransactionEvent) -> Result<()>
}
```

#### 2.2 策略生命周期集成
```rust
// 策略创建时注册监控
let strategy = OptimizedTradingStrategy::new(...);
strategy_manager.register_mint_for_monitoring(mint, strategy.clone()).await;

// 策略停止时取消监控  
strategy_manager.unregister_mint_monitoring(&mint).await;
```

## 实现细节

### 3. 关键技术实现

#### 3.1 gRPC订阅请求构建
基于官方TypeScript例子的订阅方式：

```rust
fn build_wallet_subscribe_request(&self) -> Result<SubscribeRequest> {
    let mut transactions = HashMap::new();
    
    transactions.insert(
        "wallet_txs".to_string(),
        SubscribeRequestFilterTransactions {
            vote: Some(false),
            failed: Some(false),                    // 只监听成功的交易
            signature: None,
            // 关键：监听包含钱包地址的所有交易
            account_include: vec![self.wallet_address.to_string()],
            account_exclude: vec![],
            account_required: vec![],
        },
    );

    Ok(SubscribeRequest {
        accounts: HashMap::default(),
        slots: HashMap::default(),
        transactions,
        transactions_status: HashMap::default(),
        blocks: HashMap::default(),
        blocks_meta: HashMap::default(),
        entry: HashMap::default(),
        commitment: Some(CommitmentLevel::Confirmed as i32),
        accounts_data_slice: Vec::default(),
        ping: None,
        from_slot: None,
    })
}
```

#### 3.2 余额变化解析
从交易的`pre_balances`、`post_balances`、`pre_token_balances`、`post_token_balances`中解析准确的数量变化：

```rust
fn parse_sol_balance_changes(
    &self,
    txn_info: &SubscribeUpdateTransactionInfo,
    wallet_address: &Pubkey,
) -> Option<(i64, u64, u64)> {
    let meta = txn_info.meta.as_ref()?;
    let transaction = txn_info.transaction.as_ref()?;
    let message = transaction.message.as_ref()?;
    
    // 找到钱包地址在account_keys中的索引
    let account_keys: Vec<Pubkey> = message.account_keys.iter()
        .map(|key| Pubkey::from_slice(key).unwrap_or_default())
        .collect();
        
    let wallet_index = account_keys.iter().position(|&key| key == *wallet_address)?;
    
    // 获取SOL余额变化
    let pre_balance = *meta.pre_balances.get(wallet_index)? as u64;
    let post_balance = *meta.post_balances.get(wallet_index)? as u64;
    
    let change = post_balance as i64 - pre_balance as i64;
    
    Some((change, pre_balance, post_balance))
}

fn parse_token_balance_changes(
    &self,
    txn_info: &SubscribeUpdateTransactionInfo,
    wallet_address: &Pubkey,
    mint: &Pubkey,
) -> Option<(i64, u64, u64)> {
    let meta = txn_info.meta.as_ref()?;
    
    // 从pre_token_balances和post_token_balances中找到对应的token账户
    let pre_token = meta.pre_token_balances.iter()
        .find(|balance| {
            balance.owner.as_ref().map(|owner| owner == &wallet_address.to_string()).unwrap_or(false) &&
            balance.mint == mint.to_string()
        })?;
        
    let post_token = meta.post_token_balances.iter()
        .find(|balance| {
            balance.owner.as_ref().map(|owner| owner == &wallet_address.to_string()).unwrap_or(false) &&
            balance.mint == mint.to_string()
        })?;
    
    let pre_amount = pre_token.ui_token_amount.as_ref()?.amount.parse::<u64>().ok()?;
    let post_amount = post_token.ui_token_amount.as_ref()?.amount.parse::<u64>().ok()?;
    
    let change = post_amount as i64 - pre_amount as i64;
    
    Some((change, pre_amount, post_amount))
}
```

#### 3.3 指令类型判断
```rust
// 基于token数量变化判断交易类型
let instruction_type = if token_change > 0 {
    WalletInstructionType::Buy   // 获得token = 买入
} else if token_change < 0 {
    WalletInstructionType::Sell  // 失去token = 卖出
} else {
    WalletInstructionType::Unknown
};
```

### 4. 处理流程

#### 4.1 监控启动流程
```
1. 策略管理器启动时，检查是否配置了钱包监控
2. 如果启用，创建WalletTransactionStream
3. WalletTransactionStream建立gRPC连接，订阅钱包地址的所有交易
4. 启动独立的监控循环，处理接收到的交易
```

#### 4.2 交易处理流程
```
1. 收到钱包相关交易 → 
2. 使用现有TransactionProcessor解析基础TokenEvent →
3. 检查是否涉及监控中的mint →
4. 如果是，进一步解析钱包交易详情 →
5. 构建WalletTransactionEvent →
6. 推送给对应的交易策略 →
7. 策略更新实际交易结果
```

#### 4.3 策略集成流程
```
1. 策略创建时，注册mint到钱包监控器
2. 策略接收WalletTransactionEvent
3. 根据instruction_type和数量变化更新策略状态
4. 策略停止时，取消mint监控
```

## 配置集成

### 5.1 配置文件扩展
在现有配置中添加钱包监控选项：

```toml
[wallet_monitoring]
enabled = true
wallet_address = "Your-Wallet-Address-Here"
commitment_level = "confirmed"
timeout_seconds = 60
```

### 5.2 环境变量支持
```bash
WALLET_MONITORING_ENABLED=true
WALLET_MONITORING_ADDRESS="Your-Wallet-Address"
```

## 错误处理和容错

### 6.1 连接容错
- 复用`ShyftStream`的指数退避重连机制
- 独立的错误指标收集
- 优雅降级：监控失败时不影响主流程

### 6.2 解析容错
- 解析失败时记录警告但不中断监控
- 提供详细的错误日志用于调试
- 支持部分解析失败的情况

### 6.3 性能考虑
- 使用DashMap实现高并发的mint注册/注销
- 独立的gRPC连接避免影响主流监控
- 可配置的批处理和缓存机制

## 测试策略

### 7.1 单元测试
- 余额变化解析逻辑测试
- 指令类型判断测试
- 事件构建测试

### 7.2 集成测试
- 与现有TransactionProcessor的集成测试
- 策略管理器集成测试
- gRPC订阅和处理测试

### 7.3 端到端测试
- 实际钱包交易监控测试
- 多mint并发监控测试
- 错误恢复测试

## 部署和监控

### 8.1 部署配置
- 独立的配置选项控制启用/禁用
- 支持热重载配置
- 向后兼容现有部署

### 8.2 运行时监控
- 钱包交易处理指标
- 监控连接状态指标
- 解析成功率指标

### 8.3 日志和调试
- 结构化日志输出
- 可配置的日志级别
- 详细的调试信息

## 未来扩展

### 9.1 多钱包支持
- 支持监控多个钱包地址
- 钱包级别的指标统计
- 钱包间的交易关联分析

### 9.2 高级过滤
- 基于交易金额的过滤
- 基于时间窗口的过滤
- 基于交易频率的过滤

### 9.3 历史数据
- 历史交易数据回溯
- 交易数据持久化
- 交易模式分析

## 实现优先级

### Phase 1: 核心功能
1. WalletTransactionStream基础架构
2. 基础的余额变化解析
3. 与策略管理器的基本集成

### Phase 2: 完善功能
1. 完整的错误处理和容错
2. 配置文件和环境变量支持
3. 基础的测试覆盖

### Phase 3: 优化和扩展
1. 性能优化和监控
2. 高级功能和过滤
3. 完整的测试和文档

---

## 文件结构

实现时建议的文件结构：
```
src/
├── streams/
│   ├── wallet/
│   │   ├── mod.rs
│   │   ├── stream.rs              # WalletTransactionStream
│   │   ├── event.rs               # WalletTransactionEvent
│   │   └── metrics.rs             # WalletStreamMetrics
├── processors/
│   ├── wallet_processor.rs        # 扩展TransactionProcessor
└── strategy/
    └── optimized_strategy_manager.rs  # 集成钱包监控
```

这个方案充分考虑了现有架构的复用性和可维护性，为后续的实现提供了明确的技术路径。