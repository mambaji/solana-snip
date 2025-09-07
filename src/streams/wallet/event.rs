use serde::{Deserialize, Serialize};
use solana_sdk::pubkey::Pubkey;
use crate::serialization::serialize_pubkey;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WalletTransactionEvent {
    // 基础信息
    pub signature: String,
    pub slot: u64,
    #[serde(serialize_with = "serialize_pubkey")]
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum WalletInstructionType {
    Buy,    // 买入指令（SOL -> Token）
    Sell,   // 卖出指令（Token -> SOL）
    Unknown,
}