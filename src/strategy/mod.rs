// pub mod token_filter;
// pub mod token_sniper;
pub mod position;
pub mod trade_signal;

// 优化后的模块
pub mod optimized_strategy_manager;
pub mod optimized_token_filter;
pub mod optimized_trading_strategy;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SellBatchConfig {
    /// 触发阈值，止盈为正、止损为负，单位：百分比
    pub threshold_pct: f64,
    /// 对剩余仓位执行的卖出比例 (0.0 ~ 1.0]
    pub sell_ratio: f64,
    /// 触发前需要满足的最小持仓时长 (秒)
    #[serde(default)]
    pub min_hold_secs: Option<u64>,
    /// 触发后的冷却期，防止重复触发 (秒)
    #[serde(default)]
    pub cooldown_secs: Option<u64>,
    /// 批次标签，便于日志排查
    #[serde(default)]
    pub label: Option<String>,
}

impl SellBatchConfig {
    pub fn label_or(&self, fallback: &str) -> String {
        self.label.clone().unwrap_or_else(|| fallback.to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrailingConfig {
    /// 激活追踪所需的涨幅百分比
    #[serde(default = "default_trailing_activate_pct")]
    pub activate_at_pct: f64,
    /// 从峰值回撤达到该百分比时触发卖出
    pub retrace_pct: f64,
    /// 对剩余仓位执行的卖出比例 (0.0 ~ 1.0]
    pub sell_ratio: f64,
    /// 激活前需要满足的最小持仓时长 (秒)
    #[serde(default)]
    pub min_hold_secs: Option<u64>,
    /// 追踪策略标签
    #[serde(default)]
    pub label: Option<String>,
    /// 触发后的冷却期 (秒)
    #[serde(default)]
    pub cooldown_secs: Option<u64>,
}

fn default_trailing_activate_pct() -> f64 {
    0.0
}

/// 策略配置 (从trading_strategy.rs移动)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrategyConfig {
    /// 买入金额 (lamports)
    pub buy_amount_lamports: u64,
    /// 最大滑点 (基点, 100 = 1%)
    #[serde(default = "default_max_slippage_bps")]
    pub max_slippage_bps: u16,
    /// 持仓时间 (秒) - 60秒后全部卖出
    #[serde(default = "default_holding_duration_seconds")]
    pub holding_duration_seconds: u64,
    /// 止损阈值 (负百分比, -20.0 = -20%)
    #[serde(default = "default_stop_loss_percentage", alias = "stop_loss_percent")]
    pub stop_loss_percentage: Option<f64>,
    /// 止盈阈值 (正百分比, 50.0 = +50%)
    #[serde(
        default = "default_take_profit_percentage",
        alias = "take_profit_percent"
    )]
    pub take_profit_percentage: Option<f64>,
    /// 是否启用紧急卖出
    #[serde(default = "default_enable_emergency_sell")]
    pub enable_emergency_sell: bool,
    /// 止盈批次配置
    #[serde(default)]
    pub take_profit_batches: Vec<SellBatchConfig>,
    /// 止损批次配置
    #[serde(default)]
    pub stop_loss_batches: Vec<SellBatchConfig>,
    /// 回撤止盈配置
    #[serde(default)]
    pub trailing_take_profit: Option<TrailingConfig>,
    /// 回撤止损配置
    #[serde(default)]
    pub trailing_stop: Option<TrailingConfig>,
}

impl Default for StrategyConfig {
    fn default() -> Self {
        Self {
            buy_amount_lamports: 100_000_000,    // 0.1 SOL
            max_slippage_bps: 300,               // 3%
            holding_duration_seconds: 60,        // 60秒
            stop_loss_percentage: Some(-20.0),   // -20% 止损
            take_profit_percentage: Some(100.0), // +100% 止盈
            enable_emergency_sell: true,
            take_profit_batches: Vec::new(),
            stop_loss_batches: Vec::new(),
            trailing_take_profit: None,
            trailing_stop: None,
        }
    }
}

impl StrategyConfig {
    pub fn resolved_take_profit_batches(&self) -> Vec<SellBatchConfig> {
        if self.take_profit_batches.is_empty() {
            if let Some(tp) = self.take_profit_percentage {
                return vec![SellBatchConfig {
                    threshold_pct: tp.abs(),
                    sell_ratio: 1.0,
                    min_hold_secs: None,
                    cooldown_secs: None,
                    label: Some("legacy-take-profit".to_string()),
                }];
            }
        }

        let mut batches = self.take_profit_batches.clone();
        batches.sort_by(|a, b| {
            a.threshold_pct
                .partial_cmp(&b.threshold_pct)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        batches
    }

    pub fn resolved_stop_loss_batches(&self) -> Vec<SellBatchConfig> {
        if self.stop_loss_batches.is_empty() {
            if let Some(sl) = self.stop_loss_percentage {
                return vec![SellBatchConfig {
                    threshold_pct: -sl.abs(),
                    sell_ratio: 1.0,
                    min_hold_secs: None,
                    cooldown_secs: None,
                    label: Some("legacy-stop-loss".to_string()),
                }];
            }
        }

        let mut batches = self.stop_loss_batches.clone();
        batches.sort_by(|a, b| {
            a.threshold_pct
                .abs()
                .partial_cmp(&b.threshold_pct.abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        batches
    }
}

fn default_max_slippage_bps() -> u16 {
    300
}
fn default_holding_duration_seconds() -> u64 {
    60
}
fn default_stop_loss_percentage() -> Option<f64> {
    Some(-20.0)
}
fn default_take_profit_percentage() -> Option<f64> {
    Some(100.0)
}
fn default_enable_emergency_sell() -> bool {
    true
}

// pub use token_filter::{TokenFilter, FilterCriteria, FilterResult, filter_token_with_default_strategy, filter_token_with_conservative_strategy};
// pub use token_sniper::{TokenSniper, example_token_sniper_usage, example_different_strategies};
pub use position::{Position, PositionStatus, TradeRecord};
pub use trade_signal::{SignalPriority, TradeSignal, TradeSignalType};

// 优化后的导出
pub use optimized_strategy_manager::{OptimizedStrategyManager, OptimizedStrategyManagerStats};
pub use optimized_token_filter::{
    filter_token_optimized, OptimizedTokenFilter, SimpleFilterResult,
};
pub use optimized_trading_strategy::{
    OptimizedPosition, OptimizedPositionStatus, OptimizedStrategyStatus, OptimizedTradingStrategy,
};
