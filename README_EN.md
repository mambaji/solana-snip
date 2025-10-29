# Solana Sniping Bot 🚀

[中文](./readme.md) | **English**

---

## 📖 Introduction

A high-performance Solana token sniping bot written in Rust, designed to quickly capture and trade newly launched tokens. The project implements same-block purchase functionality, enabling transactions at the moment of token creation.

## ✨ Features

- ⚡ **Same-Block Sniping**: Purchase tokens in the same block they are created
- 🎯 **Multi-Platform**: Supports Pump.fun, Raydium, and other major DEX platforms
- 📡 **Real-time Monitoring**: Monitor on-chain transactions using gRPC streaming
- 🔧 **Configurable**: Flexible trading strategy configuration via `config.toml`
- 💰 **Wallet Tracking**: Track specific wallet addresses for trading activities
- ⚙️ **Compute Unit Optimization**: Dynamic priority fee adjustment for better success rate

## 🚧 Project Status

**Current Stage: Basic Implementation**

- ✅ Same-block purchase functionality implemented
- ⚠️ Profitability features need improvement
- 🔨 Areas for optimization:
  - Token selection criteria refinement
  - Sell timing logic optimization
  - Risk management strategies enhancement

**Note**: The bot can successfully execute same-block purchases, but achieving consistent profitability requires further refinement of token selection and exit strategies.

## 📋 Tech Stack

- **Language**: Rust
- **Async Runtime**: Tokio
- **RPC Service**: Shyft RPC/gRPC
- **Transaction Acceleration**: Zeroshot (0slot.trade)
- **On-chain Interaction**: Solana SDK 2.1.7
- **Concurrent Processing**: DashMap for lock-free operations
- **IDL Parsing**: Custom parsers for Pump.fun and Raydium

## 🛠️ Quick Start

### Prerequisites

- Rust 1.70+
- Solana CLI
- Shyft API Key (get it from [Shyft](https://shyft.to))
- Zeroshot Account (optional, for faster transactions)

### Installation

1. **Clone the repository**
```bash
git clone https://github.com/your-username/solana-sniping.git
cd solana-sniping
```

2. **Configure environment variables**
```bash
cp .env.example .env
# Edit .env file with your configuration
nano .env
```

Required environment variables:
```bash
SHYFT_API_KEY=your_shyft_api_key
WALLET_PRIVATE_KEY=your_wallet_private_key
```

3. **Modify configuration file**
```bash
nano config.toml
```

4. **Build and run**
```bash
# Build release version
cargo build --release

# Run the bot
cargo run --release
```

## ⚙️ Configuration

Main configuration file: `config.toml`

### Trading Strategy Configuration

```toml
[strategy.trading]
buy_amount_lamports = 1000000        # Buy amount in lamports (0.001 SOL)
take_profit_percent = 200.0          # Fallback take profit when batches empty
stop_loss_percent = 50.0             # Fallback stop loss when batches empty
max_positions = 1                    # Maximum concurrent positions
holding_duration_seconds = 60        # Timed emergency sell guard
enable_emergency_sell = true         # Allow emergency sell when price missing

take_profit_batches = [
    { threshold_pct = 80.0, sell_ratio = 0.5, min_hold_secs = 30, cooldown_secs = 10, label = "TP-80" },
    { threshold_pct = 150.0, sell_ratio = 1.0, min_hold_secs = 60, label = "TP-150" }
]

stop_loss_batches = [
    { threshold_pct = -20.0, sell_ratio = 0.4, min_hold_secs = 15, cooldown_secs = 10, label = "SL-20" },
    { threshold_pct = -40.0, sell_ratio = 1.0, min_hold_secs = 30, label = "SL-40" }
]

[strategy.trading.trailing_take_profit]
activate_at_pct = 120.0
retrace_pct = 25.0
sell_ratio = 0.6
min_hold_secs = 60
label = "Trailing-TP"
cooldown_secs = 30

[strategy.trading.trailing_stop]
activate_at_pct = 0.0
retrace_pct = 15.0
sell_ratio = 0.5
min_hold_secs = 30
label = "Trailing-SL"
cooldown_secs = 20

[strategy.token_filter]
min_liquidity_sol = 100000000        # Minimum liquidity (0.1 SOL)
max_market_cap = 100000000000000     # Maximum market cap
min_volume_24h = 1000000000          # Minimum 24h volume
max_holders = 10000                  # Maximum holders
```

### Network Configuration

```toml
[shyft]
rpc_endpoint = "https://rpc.shyft.to"
grpc_endpoint = "https://mainnet.solana.shyft.to"
default_priority_fee = 100000
max_priority_fee = 10000000

[zeroshot]
default_tip_lamports = 1000000       # Default tip (0.001 SOL)
max_tip_lamports = 100000000         # Maximum tip (0.1 SOL)
```

### Compute Budget Settings

```toml
[compute_budget.pumpfun_buy]
compute_units = 120000

[compute_budget.defaults]
buy_default_tier = "lightning"       # lightning/priority/standard/economy
sell_default_tier = "standard"
emergency_sell_tier = "priority"
```

## 📁 Project Structure

```
solana-sniping-main/
├── src/
│   ├── bin/
│   │   └── main.rs              # Main entry point
│   ├── config/
│   │   ├── app_config.rs        # Application configuration
│   │   └── config_manager.rs    # Configuration management
│   ├── executor/
│   │   ├── optimized_executor_manager.rs  # Transaction executor
│   │   ├── transaction_builder.rs         # Transaction builder
│   │   └── blockhash_cache.rs            # Blockhash cache
│   ├── processors/
│   │   ├── token_detector.rs    # Token detection logic
│   │   └── processor.rs         # Transaction processor
│   ├── strategy/
│   │   ├── optimized_trading_strategy.rs  # Trading strategy
│   │   ├── optimized_token_filter.rs      # Token filter
│   │   └── position.rs                    # Position management
│   ├── streams/
│   │   ├── shyft/               # Shyft stream integration
│   │   └── wallet/              # Wallet monitoring
│   └── utils/
│       ├── token_balance_client.rs  # Token balance queries
│       └── event_logger.rs          # Event logging
├── config.toml                   # Configuration file
├── Cargo.toml                   # Project dependencies
└── readme.md                    # Chinese README
```

## 🎯 How It Works

1. **Token Detection**: Monitors blockchain for new token creation events
2. **Filtering**: Applies configured filters (liquidity, market cap, etc.)
3. **Execution**: Constructs and sends buy transactions with optimized compute units
4. **Monitoring**: Tracks positions and executes sell orders based on strategy
5. **Risk Management**: Implements stop-loss and take-profit mechanisms

## 💡 Usage Examples

### Basic Sniping Mode

```bash
# Run with default configuration
cargo run --release
```

### Wallet Monitoring Mode

Enable wallet monitoring in `config.toml`:

```toml
[wallet_monitoring]
enabled = true
wallet_address = "YOUR_TARGET_WALLET_ADDRESS"
commitment_level = "confirmed"
```

### Custom Buy Amount

Modify in `config.toml`:

```toml
[strategy.trading]
buy_amount_lamports = 5000000  # 0.005 SOL
```

## 🔍 Monitoring & Logs

Logs are stored in the project directory with detailed information about:
- Token detection events
- Transaction execution results
- Position updates
- Error messages

Configure logging in `config.toml`:

```toml
[logging]
level = "info"              # debug/info/warn/error
file_enabled = true
console_enabled = true
```

## ⚠️ Disclaimer

- **Educational Purpose**: This project is for educational and research purposes only
- **High Risk**: Cryptocurrency trading involves substantial risk of loss
- **No Warranty**: Developers are not responsible for any financial losses
- **Compliance**: Ensure compliance with local laws and regulations
- **Use at Your Own Risk**: Test thoroughly with small amounts before scaling up

## 🤝 Contributing & Contact

Have ideas, suggestions, or need custom development? Feel free to reach out!

### Contact

- **Telegram**: [@leesam_solana](https://t.me/leesam_solana)

### How to Contribute

1. Fork the repository
2. Create your feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'Add some amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

All contributions are welcome:
- Bug fixes
- Feature implementations
- Documentation improvements
- Strategy optimizations
- Test cases

## 📝 Roadmap

### Short-term Goals
- [ ] Improve token selection algorithms with machine learning
- [ ] Optimize sell strategies with dynamic exit conditions
- [ ] Add support for more DEX platforms (Orca, Meteora)
- [ ] Implement more precise risk management mechanisms

### Long-term Goals
- [ ] Add backtesting functionality with historical data
- [ ] Develop Web UI interface for easier configuration
- [ ] Implement portfolio management features
- [ ] Add multi-wallet support
- [ ] Create comprehensive API documentation

## 🐛 Known Issues

- Profitability depends heavily on market conditions
- Network latency can affect same-block success rate
- High gas fees during peak times may reduce margins

## 📚 Resources

- [Solana Documentation](https://docs.solana.com/)
- [Shyft API Docs](https://docs.shyft.to/)
- [Pump.fun](https://pump.fun/)
- [Raydium](https://raydium.io/)

## 🙏 Acknowledgments

Thanks to all the open-source projects that made this possible:
- Solana Labs
- Shyft Team
- Rust Community

## 📄 License

MIT License

Copyright (c) 2024

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

---

**⭐ If this project helps you, please give it a star!**

**🔗 [Switch to Chinese Version (切换到中文版)](./readme.md)**
