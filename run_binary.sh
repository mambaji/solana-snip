#!/bin/bash

# 加载 .env 文件
if [ -f ".env" ]; then
    source .env
else
    echo "Error: .env file not found"
    exit 1
fi

# 设置默认环境变量
export RUST_LOG="${RUST_LOG:-info}"
export RUST_BACKTRACE="${RUST_BACKTRACE:-1}"

# 运行二进制文件
./solana-sniping "$@"