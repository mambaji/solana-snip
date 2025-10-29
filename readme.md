# Solana 狙击机器人 🚀

**中文** | [English](./README_EN.md)

---

### 📖 项目简介

这是一个基于 Rust 开发的 Solana 链上狙击交易机器人，主要用于快速捕捉和交易新发布的代币。项目实现了同区块购买的核心功能，能够在代币创建的第一时间完成交易。

### ✨ 主要特性

- ⚡ **同区块狙击**：实现了同区块购买功能，能够在代币创建时快速完成交易
- 🎯 **多平台支持**：支持 Pump.fun 和 Raydium 等主流 DEX 平台
- 📡 **实时监控**：使用 gRPC 流式传输实时监控链上交易
- 🔧 **可配置化**：通过 `config.toml` 灵活配置交易策略和参数
- 💰 **钱包监控**：可以跟踪特定钱包地址的交易活动
- ⚙️ **计算单元优化**：动态调整优先费用，提高交易成功率

### 🚧 项目状态

**当前阶段：基础功能实现**

- ✅ 同区块购买功能已实现
- ⚠️ 盈利功能尚未完善
- 🔨 需要优化的部分：
  - 选币条件的完善
  - 卖出时机的判断
  - 风控策略的优化

### 📋 技术栈

- **语言**：Rust
- **异步运行时**：Tokio
- **RPC 服务**：Shyft RPC/gRPC
- **交易加速**：Zeroshot (0slot.trade)
- **链上交互**：Solana SDK 2.1.7

### 🛠️ 快速开始

#### 前置要求

- Rust 1.70+
- Solana CLI
- Shyft API Key
- Zeroshot 账户（可选）

#### 安装步骤

1. 克隆项目
```bash
git clone https://github.com/your-username/solana-sniping.git
cd solana-sniping
```

2. 配置环境变量
```bash
cp .env.example .env
# 编辑 .env 文件，填入你的配置
```

3. 修改配置文件
```bash
# 编辑 config.toml，配置你的交易参数
vim config.toml
```

4. 编译运行
```bash
cargo build --release
cargo run --release
```

### ⚙️ 配置说明

主要配置文件：`config.toml`

```toml
[strategy.trading]
buy_amount_lamports = 1000000        # 购买金额（lamports）
take_profit_percent = 200.0          # 批次为空时回退使用
stop_loss_percent = 50.0             # 批次为空时回退使用
max_positions = 1                    # 最大并发持仓
holding_duration_seconds = 60        # 持仓时间兜底
enable_emergency_sell = true         # 允许紧急卖出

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
min_liquidity_sol = 100000000        # 最小流动性
max_market_cap = 100000000000000     # 最大市值
```

### 📁 项目结构

```
solana-sniping-main/
├── src/
│   ├── bin/              # 主程序入口
│   ├── config/           # 配置管理
│   ├── executor/         # 交易执行器
│   ├── processors/       # 交易处理器
│   ├── strategy/         # 交易策略
│   ├── streams/          # 数据流监控
│   └── utils/            # 工具函数
├── config.toml           # 配置文件
├── Cargo.toml           # 项目依赖
└── readme.md            # 本文件
```

### ⚠️ 免责声明

- 本项目仅供学习和研究使用
- 加密货币交易存在高风险，请谨慎使用
- 使用本项目造成的任何损失，开发者不承担责任
- 请遵守当地法律法规

### 🤝 贡献与合作

如果你有好的想法、建议或者需要二次开发，欢迎随时联系我！

**联系方式：**
- Telegram: [@leesam_solana](https://t.me/leesam_solana)

也欢迎提交 Issue 和 Pull Request！

### 📝 开发计划

- [ ] 完善选币条件算法
- [ ] 优化卖出策略
- [ ] 增加更多 DEX 平台支持
- [ ] 实现更精准的风控机制
- [ ] 添加回测功能
- [ ] Web UI 界面

### 📄 许可证

MIT License

---

**⭐ 如果这个项目对你有帮助，请给个 Star！**

**🔗 [Switch to English Version (切换到英文版)](./README_EN.md)**
