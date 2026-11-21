# NTE Gacha Export | 异环零风险抽卡统计与导出工具

简体中文 | [English](./docs/README_EN.md)

面向 **《异环》（Neverness to Everness / NTE）** 全区服、全平台玩家的开源抽卡记录统计与导出桌面应用（基于 **Tauri v2 + Rust + React 19**）。

> [!IMPORTANT]
> **零封号风险设计原则**
> 本工具**全程离线运行**，不注入进程、不读取内存、不加载内核驱动（不使用 `WinDivert` / `Npcap` / `pktmon`）、不抓包、不模拟键鼠自动翻页。玩家使用系统/显卡/主机/手机自带录屏或截图手动翻完记录，甚至可先关闭游戏，再拖入工具离线分析。

## 核心特性

- **零侵入多源导入**：
  - 离线拖入录屏视频（WebView 原生硬件解码自动提取稳定翻页帧，免打包 `ffmpeg`）
  - 离线批量截图导入（自适应裁剪 + 骰子点数图标计数 + HSV 稀有度色域双校验）
  - 兼容只读导入社区导出格式（`nte-history-export v1`、`nte-gacha-export v2.1`）及本工具原生 JSON
- **官方全 9 语种自动识别**：完整对齐官方 `NTE_Assets` 全部 9 语种（`zh-Hans` / `zh-Hant` / `en` / `ja` / `ko` / `de` / `es` / `fr` / `ru`，`zh-CN` 自动归一至 `zh-Hans`）；界面默认自动跟随系统语言，导入录屏/截图时**自动识别游戏画面语种与卡池**，无需手动选择，跨语言记录通过规范 `item_id` 无缝合并。
- **NTE 专用规则引擎**：
  - **限定棋盘**：90 抽硬保底（无 50/50 必出当期 UP）、自动剔除「集点赠礼 / 沉眠地」非抽数条目、支持复刻期分期统计
  - **标准棋盘**：90 抽硬保底与出货统计
  - **弧盘研募**：60 抽 S 保底 / 80 抽 UP 大保底、25/75 不歪率与限定均抽统计
  - **活动盲盒**：15 抽有限池记录留存（突破官方仅保留最近 200 条 / 棋盘 6 个月的限制）
- **低置信度人工校对台**：识别置信度不足、稀有度颜色冲突或新版本未知物品时提供原图切片对照修正。
- **多账号持久化与导出**：分 Profile 原子存储 + 写前滚动备份，支持导出原生 JSON、多 Sheet Excel（`.xlsx`）、CSV 与汇总长图（`.png`）。

## 文档导航

- [架构设计](./docs/ARCHITECTURE.md)
- [数据规范与去重算法](./docs/DATA_SCHEMA.md)
- [离线视觉识别与 OCR 管线](./docs/OCR_PIPELINE.md)

## 本地开发

环境要求：Node.js 22+、`pnpm` 10+、Rust 1.85+（如本地运行完整 Tauri 桌面窗口，Linux 需安装 Tauri v2 系统依赖 `libwebkit2gtk-4.1-dev` 等）。

```bash
# 安装前端依赖
pnpm install

# 前端开发预览（浏览器降级模式）
pnpm dev

# 前端类型检查、单元测试与构建
pnpm typecheck
pnpm test
pnpm build

# Rust 核心工作区测试（不依赖 WebKit GTK，可在无头环境运行）
cargo test

# 运行完整 Tauri 桌面应用
pnpm tauri dev

# 从 Waifus-Grace/NTE_Assets 同步更新 10 语种字典包
python3 tools/sync-dict/sync_dict.py --from-github --out dict-pack
```

## 致谢

- [Waifus-Grace/NTE_Assets](https://github.com/Waifus-Grace/NTE_Assets) — 游戏数据表与多语言本地化文本参考来源
- [Anong0u0/NTE_Gacha_Exporter](https://github.com/Anong0u0/NTE_Gacha_Exporter)（`MIT License`）— NTE 卡池规则、资产映射思路与导出格式参考
- [GreatV/oar-ocr](https://github.com/GreatV/oar-ocr)（`Apache-2.0`）— 纯 Rust ONNX Runtime PaddleOCR 工具链

## License

[MIT](./LICENSE)
