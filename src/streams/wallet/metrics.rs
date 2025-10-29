use std::time::Instant;

#[derive(Debug, Clone)]
pub struct WalletStreamMetrics {
    pub wallet_transactions_processed: u64,
    pub monitored_transactions_found: u64,
    pub connection_errors: u64,
    pub reconnection_attempts: u64,
    pub last_connection_time: Option<Instant>,
}

impl Default for WalletStreamMetrics {
    fn default() -> Self {
        Self {
            wallet_transactions_processed: 0,
            monitored_transactions_found: 0,
            connection_errors: 0,
            reconnection_attempts: 0,
            last_connection_time: None,
        }
    }
}
