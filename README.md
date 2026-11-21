# NTE Gacha Export | 异环零风险离线抽卡统计与导出工具

简体中文 | [English](./docs/README_EN.md)

面向 **《异环》（Neverness to Everness / NTE）** 全区服、全平台玩家的开源抽卡记录统计与导出桌面应用（基于 **Tauri v2 + Rust 2024 + React 19 + Vite 8 + Tailwind CSS v4 + TypeScript 7 + Oxc + ECharts 6**）。

> [!IMPORTANT]
> **零封号风险离线架构**
> 本工具**不运行实时抓包、不安装内核驱动（不加载 `Npcap` / `WinDivert`）、不注入进程、不读取内存、不模拟键鼠操作**，也彻底无需折腾多语种 OCR 模型。
> 玩家可使用 Windows 系统自带 `pktmon`、Wireshark 或路由器在外部录制标准 `.pcapng` / `.pcap` 文件（可先关闭游戏），再离线导入本工具解码；或直接导入社区导出 JSON。

## 核心特性

- **纯 Rust 离线 `.pcapng` / `.pcap` 解码（0 OCR、0 外部驱动依赖）**：
  - 原生解析 `.pcap`（LE/BE，微秒/纳秒）与 `.pcapng`（含 Windows `pktmon etl2pcap` 输出、多网卡 IDB 与自定义块）
  - 内置 Ethernet / VLAN / Raw IP / Loopback / SLL / IPv4 分片重组 / IPv6 解包，支持 UE5 非字节对齐（0–7 bit 偏移）UDP 历史记录解码
  - 直接还原规范 `item_id`、精确时间戳与骰子点数，全区服、全语种 **100% 精准**
- **外部 JSON 兼容导入**：
  - 只读兼容导入 `nte-history-export v1`（StarDB / `Golumpa/nte-exporter`）、`nte-gacha-export v2.1`（`Anong0u0/NTE_Gacha_Exporter`）及本工具原生 `nte-gacha-record v1.0`
- **官方全 9 语种自动适配与官方头像动态缓存**：
  - 对齐官方 `NTE_Assets` 全部 9 语种（`zh-Hans` / `zh-Hant` / `en` / `ja` / `ko` / `de` / `es` / `fr` / `ru`，`zh-CN` 自动归一至 `zh-Hans`）
  - 界面默认自动跟随系统语言，顶部栏支持一键切换 9 语种与深浅色主题，切换语言即可实时翻译全部已入库抽卡记录
  - 运行时按 `dict-pack/core.json` 中记录的官方资产路径按需拉取角色/弧盘 256×256 官方头像并持久化缓存到本地（魔数校验 + SSRF 路径防护，仓库内零打包版权图片）
- **NTE 专用规则引擎与双图统计**：
  - **限定棋盘**：90 抽硬保底（无 50/50 必出当期 UP）、自动剔除「集点赠礼 / 沉眠地 / 追击奖励」非抽数条目
  - **标准棋盘**：90 抽硬保底与出货统计
  - **弧盘研募**：60 抽 S 保底 / 80 抽 UP 大保底、25/75 不歪率与限定均抽统计
  - **活动盲盒**：15 抽有限池记录留存（突破官方仅保留最近 200 条 / 棋盘 6 个月的限制）
  - 配备 ECharts 6 稀有度分布与 S 级出货抽数分布双图、带官方头像的 S 级出货时间线与虚拟滚动明细表
- **多账号持久化与导出**：分 Profile 原子存储 + 写前滚动备份（最多保留 20 份），支持导出原生 JSON、多 Sheet Excel（`.xlsx`，`rust_xlsxwriter`）与 CSV。

## 文档导航

- [架构设计](./docs/ARCHITECTURE.md)
- [离线 PCAP 解码管线](./docs/PCAP_PIPELINE.md)
- [数据规范与去重算法](./docs/DATA_SCHEMA.md)

## 本地开发

环境要求：Node.js 24+、`pnpm` 12+、Rust 1.90+（如本地运行完整 Tauri 桌面窗口，Linux 需安装 Tauri v2 系统依赖 `libwebkit2gtk-4.1-dev` 等）。

```bash
# 安装前端依赖
pnpm install

# 前端开发预览（浏览器降级模式）
pnpm dev

# 全量校验（TypeScript 7 / Oxlint / Oxfmt / Vitest 5 / Vite 8 构建 / Rust 全工作区单测）
pnpm check:all

# 运行完整 Tauri 桌面应用
pnpm tauri:dev

# 从 Waifus-Grace/NTE_Assets 同步更新 9 语种官方字典包与官方图标路径
python3 tools/sync-dict/sync_dict.py --from-github --out dict-pack
```

## 致谢

- [Waifus-Grace/NTE_Assets](https://github.com/Waifus-Grace/NTE_Assets) — 游戏数据表与官方 9 语种本地化文本参考来源
- [Anong0u0/NTE_Gacha_Exporter](https://github.com/Anong0u0/NTE_Gacha_Exporter)（`MIT License`）— NTE 卡池规则、资产映射与导出格式参考

## License

[MIT](./LICENSE)
