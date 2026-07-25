# RustSplit 需求文档

## 1. 项目概述

### 1.1 项目名称
RustSplit — 文件切分、合并与加密工具

### 1.2 项目目标
开发一款基于 Rust 的命令行工具，支持将大文件按指定策略切分为多个小文件，并可将切分后的文件完整合并还原。同时提供 AES-256 加密/解密能力，确保切分后文件的隐私安全。

### 1.3 目标用户
- 需要将大文件拆分以便传输（邮件附件、网盘上传限制）的用户
- 需要对敏感文件进行加密存储的用户
- 需要在受限存储介质（U盘、FAT32 分区）上搬运大文件的用户

---

## 2. 功能需求

### 2.1 文件切分（Split）

| 编号 | 需求描述 | 优先级 |
|------|----------|--------|
| S-01 | 按指定块大小切分文件（支持 KB/MB/GB 单位） | P0 |
| S-02 | 按指定份数切分文件 | P0 |
| S-03 | 自动计算块大小，按目标份数均分 | P1 |
| S-04 | 切分后生成元数据文件（`.rsmeta`），记录原始文件名、大小、哈希值、切分时间、块数量、块大小 | P0 |
| S-05 | 切分后每个分块文件命名为 `<原文件名>.part001`, `.part002` ... | P0 |
| S-06 | 支持切分目录（递归打包后切分） | P2 |

### 2.2 文件合并（Merge）

| 编号 | 需求描述 | 优先级 |
|------|----------|--------|
| M-01 | 根据元数据文件自动合并所有分块 | P0 |
| M-02 | 合并后校验 SHA-256 哈希值，与元数据中的原始哈希比对 | P0 |
| M-03 | 支持指定输出路径 | P0 |
| M-04 | 合并时检测分块是否完整，缺失或损坏时给出明确错误提示 | P1 |
| M-05 | 支持合并前预览（列出分块信息、原始文件信息，不执行合并） | P2 |

### 2.3 加密/解密（Encrypt/Decrypt）

| 编号 | 需求描述 | 优先级 |
|------|----------|--------|
| E-01 | 支持 AES-256-GCM 对称加密 | P0 |
| E-02 | 用户通过密码派生密钥，使用 Argon2id 算法（内存 64MB，迭代 3 次，并行度 4） | P0 |
| E-03 | 切分时可选启用加密，每个分块独立加密 | P0 |
| E-04 | 加密后的分块文件扩展名为 `.part001.enc` | P1 |
| E-05 | 元数据文件本身也加密保护（防止泄露原始文件名和结构信息） | P1 |
| E-06 | 合并时输入正确密码后自动解密 | P0 |
| E-07 | 密码错误时给出明确提示，不输出任何部分解密的数据 | P0 |
| E-08 | 支持独立的 encrypt/decrypt 子命令，对任意文件加解密 | P2 |

### 2.4 通用需求

| 编号 | 需求描述 | 优先级 |
|------|----------|--------|
| G-01 | 命令行界面（CLI），使用 clap 解析参数 | P0 |
| G-02 | 显示处理进度条（indicatif） | P1 |
| G-03 | 支持 `--force` 覆盖已存在的输出文件 | P1 |
| G-04 | 支持 `--dry-run` 预览操作，不实际执行 | P2 |
| G-05 | 详细的错误信息和退出码 | P0 |
| G-06 | 支持 `--verbose` / `--quiet` 控制日志输出级别 | P1 |

---

## 3. 非功能需求

### 3.1 性能
- 切分/合并速度不低于磁盘 I/O 瓶颈的 90%（加密开销可接受）
- 使用流式处理，内存占用不超过 64MB（不读取整个文件到内存）
- 支持大文件（> 4GB）

### 3.2 安全
- 加密算法：AES-256-GCM（认证加密，防篡改）
- 密钥派生：Argon2id（抗 GPU/ASIC 暴力破解）
- 每个分块使用独立的随机 nonce（96 bit）
- 密码不以任何形式存储在文件中
- 内存中的密钥使用后尽快清零

### 3.3 可靠性
- 合并时必须校验哈希，确保数据完整性
- 加密分块必须验证 GCM 认证标签，检测篡改
- 处理中断时不产生损坏的半成品文件（先写临时文件，成功后原子重命名）

### 3.4 可移植性
- 支持 Windows、Linux、macOS
- 分块文件名使用通用格式，跨平台兼容

### 3.5 可维护性
- 核心逻辑与 CLI 层分离，方便后续作为库使用
- 模块化设计：split、merge、crypto、meta 各自独立

---

## 4. 命令行接口设计

### 4.1 切分命令

```bash
rustsplit split <FILE> [OPTIONS]

参数:
  <FILE>                要切分的源文件路径

选项:
  -s, --size <SIZE>     每块大小，如 100MB、1GB（与 --parts 互斥）
  -p, --parts <N>       切分为 N 份（与 --size 互斥）
  -o, --output <DIR>    输出目录（默认为当前目录）
  -e, --encrypt         启用加密（交互式输入密码）
  --password <PASS>     直接指定密码（不推荐，会出现在 shell 历史中）
  -f, --force           覆盖已存在的输出文件
  -v, --verbose         详细输出
  -q, --quiet           静默模式
```

### 4.2 合并命令

```bash
rustsplit merge <META_FILE> [OPTIONS]

参数:
  <META_FILE>           元数据文件路径（.rsmeta 或 .rsmeta.enc）

选项:
  -o, --output <FILE>   输出文件路径（默认使用元数据中记录的原始文件名）
  --password <PASS>     直接指定密码（加密分块时需要）
  -f, --force           覆盖已存在的输出文件
  --dry-run             仅预览，不执行合并
  -v, --verbose         详细输出
  -q, --quiet           静默模式
```

### 4.3 信息命令

```bash
rustsplit info <META_FILE>

# 显示元数据内容：原始文件名、大小、哈希、分块数量、是否加密、切分时间
```

---

## 5. 文件格式设计

### 5.1 分块文件命名
```
<原文件名>.part001        # 未加密
<原文件名>.part001.enc    # 已加密
```

### 5.2 元数据文件（.rsmeta）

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
    {"index": 1, "name": "video.mp4.part001", "sha256": "..."},
    {"index": 2, "name": "video.mp4.part002", "sha256": "..."}
  ]
}
```

### 5.3 加密分块文件格式
```
[12 bytes nonce][N bytes ciphertext][16 bytes GCM tag]
```

### 5.4 加密元数据文件格式
```
[12 bytes nonce][N bytes encrypted JSON][16 bytes GCM tag]
```

密钥派生参数（salt）存储在加密元数据文件头部：
```
[32 bytes salt][12 bytes nonce][N bytes ciphertext][16 bytes GCM tag]
```

---

## 6. 技术选型

| 依赖 | 用途 |
|------|------|
| `clap` (4.x) | CLI 参数解析 |
| `aes-gcm` | AES-256-GCM 加密 |
| `argon2` | 密码派生密钥 |
| `sha2` | SHA-256 哈希计算 |
| `indicatif` | 进度条显示 |
| `serde` / `serde_json` | 元数据序列化 |
| `rand` | 生成随机 salt 和 nonce |
| `anyhow` | 错误处理 |
| `tracing` | 日志 |

---

## 7. 模块架构

```
src/
├── main.rs              # CLI 入口
├── cli.rs               # clap 参数定义
├── split.rs             # 切分逻辑
├── merge.rs             # 合并逻辑
├── crypto.rs            # 加密/解密/密钥派生
├── meta.rs              # 元数据读写
├── hash.rs              # 哈希计算
├── progress.rs          # 进度条封装
└── error.rs             # 错误类型定义
```

---

## 8. 使用示例

```bash
# 按 100MB 切分文件
rustsplit split large_video.mp4 -s 100MB -o ./chunks

# 按 5 份切分并加密
rustsplit split secret.doc -p 5 -e -o ./chunks

# 合并文件
rustsplit merge ./chunks/large_video.mp4.rsmeta -o restored_video.mp4

# 合并加密文件（会提示输入密码）
rustsplit merge ./chunks/secret.doc.rsmeta.enc -o restored.doc

# 查看元数据
rustsplit info ./chunks/large_video.mp4.rsmeta
```

---

## 9. 验收标准

### 9.1 基本功能
- [ ] 切分后的文件能完整合并还原，SHA-256 一致
- [ ] 按大小切分和按份数切分均正常工作
- [ ] 加密切分后，不输入密码无法还原文件
- [ ] 密码错误时拒绝解密，不输出部分数据
- [ ] 大文件（> 4GB）切分/合并正常

### 9.2 错误处理
- [ ] 分块缺失时给出明确提示
- [ ] 分块损坏（哈希不匹配）时给出明确提示
- [ ] 输出路径已存在且未指定 `--force` 时拒绝覆盖

### 9.3 性能
- [ ] 切分 1GB 文件耗时 < 10 秒（SSD）
- [ ] 内存占用 < 64MB

---

## 10. 版本规划

### v0.1.0 — 基础切分合并
- 按大小/份数切分
- 合并 + 哈希校验
- CLI 基础框架

### v0.2.0 — 加密支持
- AES-256-GCM 加密/解密
- Argon2id 密钥派生
- 加密元数据

### v0.3.0 — 用户体验
- 进度条
- 详细/静默模式
- dry-run 预览

### v0.4.0 — 高级功能
- 目录切分
- 独立 encrypt/decrypt 子命令
- 并行处理优化
