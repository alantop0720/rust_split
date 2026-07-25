# RustSplit

基于 Rust 的文件切分、合并与加密命令行工具。

支持将大文件按指定大小或份数切分为多个小文件，合并时自动校验 SHA-256 确保数据完整性，并提供 AES-256-GCM 加密保护敏感文件。

## 快速开始

### 环境要求

- Rust 1.70+（推荐使用 [rustup](https://rustup.rs/) 安装）

### 安装

```bash
# 从源码构建
git clone <repo-url>
cd rust_split
cargo build --release

# 可执行文件位于
# target/release/rustsplit
```

### 运行示例

```bash
# 按 100MB 切分文件
rustsplit split large_video.mp4 -s 100MB -o ./chunks

# 按 5 份切分文件
rustsplit split archive.tar -p 5 -o ./chunks

# 合并还原文件
rustsplit merge ./chunks/large_video.mp4.rsmeta -o restored_video.mp4

# 加密切分（交互式输入密码）
rustsplit split secret.doc -p 3 -e -o ./chunks

# 合并加密文件（交互式输入密码）
rustsplit merge ./chunks/secret.doc.rsmeta.enc -o restored.doc

# 查看元数据信息
rustsplit info ./chunks/large_video.mp4.rsmeta
```

## 架构概览

```
src/
├── main.rs          CLI 入口与子命令分发
├── cli.rs           clap 参数定义（split / merge / info）
├── error.rs         统一错误类型
├── meta.rs          元数据结构体与序列化（明文 / 加密）
├── hash.rs          流式 SHA-256 计算
├── crypto.rs        AES-256-GCM 加解密 + Argon2id 密钥派生
├── split.rs         切分主逻辑（流式读取，原子写入）
├── merge.rs         合并主逻辑 + info 命令
└── progress.rs      进度条封装（indicatif）
```

**数据流：**

```
                          ┌──────────────┐
                          │  源文件       │
                          └──────┬───────┘
                                 │
                   ┌─────────────▼─────────────┐
                   │        split 命令          │
                   │  流式读取 → 按块切分        │
                   │  可选: AES-256-GCM 加密     │
                   └─────────────┬─────────────┘
                                 │
              ┌──────────────────┼──────────────────┐
              ▼                  ▼                   ▼
        .part001           .part002    ...    .rsmeta
       (.part001.enc)     (.part002.enc)     (.rsmeta.enc)
              │                  │                   │
              └──────────────────┼──────────────────┘
                                 │
                   ┌─────────────▼─────────────┐
                   │        merge 命令          │
                   │  按序合并 → SHA-256 校验    │
                   │  可选: AES-256-GCM 解密     │
                   └─────────────┬─────────────┘
                                 │
                          ┌──────▼───────┐
                          │  还原文件     │
                          └──────────────┘
```

## CLI 参考

### 通用选项

| 选项 | 说明 |
|------|------|
| `-v, --verbose` | 详细输出 |
| `-q, --quiet` | 静默模式 |
| `-h, --help` | 显示帮助 |
| `-V, --version` | 显示版本号 |

### `split` — 切分文件

```
rustsplit split [OPTIONS] <FILE>
```

| 选项 | 说明 |
|------|------|
| `<FILE>` | 源文件路径 |
| `-s, --size <SIZE>` | 每块大小，如 `100MB`、`1GB`（与 `--parts` 互斥） |
| `-p, --parts <N>` | 切分为 N 份（与 `--size` 互斥） |
| `-o, --output <DIR>` | 输出目录（默认当前目录） |
| `-e, --encrypt` | 启用加密，交互式输入密码 |
| `--password <PASS>` | 直接指定密码（不推荐，会出现在 shell 历史中） |
| `-f, --force` | 覆盖已存在的输出文件 |

### `merge` — 合并文件

```
rustsplit merge [OPTIONS] <META_FILE>
```

| 选项 | 说明 |
|------|------|
| `<META_FILE>` | 元数据文件路径（`.rsmeta` 或 `.rsmeta.enc`） |
| `-o, --output <FILE>` | 输出文件路径（默认使用元数据中的原始文件名） |
| `--password <PASS>` | 直接指定密码 |
| `-f, --force` | 覆盖已存在的输出文件 |

### `info` — 查看元数据

```
rustsplit info [OPTIONS] <META_FILE>
```

| 选项 | 说明 |
|------|------|
| `<META_FILE>` | 元数据文件路径 |
| `--password <PASS>` | 加密元数据的密码 |

## 文件格式

### 分块文件命名

```
未加密: <原文件名>.part001, .part002, ...
已加密: <原文件名>.part001.enc, .part002.enc, ...
```

### 元数据文件（.rsmeta）

```json
{
  "version": 1,
  "original_name": "video.mp4",
  "original_size": 1073741824,
  "original_sha256": "a1b2c3d4...",
  "chunk_size": 104857600,
  "chunk_count": 10,
  "encrypted": false,
  "created_at": "2026-06-16T12:00:00Z",
  "chunks": [
    { "index": 1, "name": "video.mp4.part001", "sha256": "..." },
    { "index": 2, "name": "video.mp4.part002", "sha256": "..." }
  ]
}
```

加密元数据额外包含 `key_salt` 字段（Argon2id 密钥派生用的随机盐值）。

### 加密文件格式

```
分块:     [12B nonce][ciphertext][16B GCM tag]
元数据:   [32B salt][12B nonce][ciphertext][16B GCM tag]
```

## 安全设计

| 项目 | 方案 |
|------|------|
| 对称加密 | AES-256-GCM（认证加密，防篡改） |
| 密钥派生 | Argon2id（64MB 内存，3 次迭代，并行度 4） |
| Nonce | 每个分块独立随机 96-bit nonce |
| 密码存储 | 不以任何形式写入文件 |
| 数据完整性 | SHA-256 哈希校验 + GCM 认证标签验证 |
| 写入安全 | 临时文件 + 原子重命名，中断不产生损坏文件 |

## 依赖

| crate | 用途 |
|-------|------|
| `clap` 4.x | CLI 参数解析 |
| `aes-gcm` 0.10 | AES-256-GCM 加密 |
| `argon2` 0.5 | 密码派生密钥 |
| `sha2` 0.10 | SHA-256 哈希 |
| `indicatif` 0.17 | 进度条 |
| `serde` / `serde_json` | JSON 序列化 |
| `rand` 0.8 | 随机数生成 |
| `anyhow` | 错误处理 |
| `tracing` | 日志 |
| `rpassword` 7 | 安全密码输入 |
| `hex` 0.4 | 十六进制编码 |
| `chrono` 0.4 | 时间戳 |

## 开发指南

### 本地开发环境搭建

```bash
# 克隆项目
git clone <repo-url>
cd rust_split

# 构建
cargo build

# 运行测试（单元 + 集成）
cargo test

# 代码检查
cargo clippy -- -D warnings

# 格式化
cargo fmt
```

### 测试

```bash
# 运行全部测试
cargo test

# 仅运行单元测试
cargo test --lib

# 仅运行集成测试
cargo test --test integration
```

集成测试覆盖场景：
- 按大小切分 → 合并 → 内容一致
- 按份数切分 → 合并 → 内容一致
- 加密切分 → 错误密码合并（失败）→ 正确密码合并 → 内容一致
- info 命令输出验证

### 提交规范

```
<类型>(<范围>): <描述>

类型: feat / fix / refactor / docs / test / chore
```

## 常见问题

**Q: 支持多大的文件？**

理论上无限制，使用流式处理，内存占用不超过 64MB。实测可正常处理 >4GB 文件。

**Q: 忘记密码怎么办？**

无法恢复。加密使用 AES-256-GCM，没有后门。

**Q: 分块文件可以单独传输吗？**

可以。每个分块独立加密（如启用），但合并时需要所有分块和元数据文件。建议将 `.rsmeta` 文件与分块一起保存。

**Q: 支持切分目录吗？**

当前版本仅支持单个文件。目录切分计划在后续版本实现。

**Q: Windows / Linux / macOS 都支持吗？**

是，纯 Rust 实现，跨平台兼容。

## 许可证

MIT
