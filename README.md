<div align="center">
  <img src="./src/assets/app-icon.png" width="96" alt="NTE Gacha Export" />
  <h1>异环抽卡统计工具 (NTE Gacha Export)</h1>
  <p>纯离线、零封号风险的《异环》全区服抽卡统计与导出桌面端（Windows / macOS / Linux）</p>
  <p><strong>简体中文</strong> | <a href="./docs/README_EN.md">English</a></p>
</div>

![主界面深色模式](./docs/images/dashboard-dark.png)

## 亮点功能

- **绝对零封号风险**：不后台抓包、不装内核驱动（无 `Npcap` / `WinDivert`）、不注入进程、不读内存、不模拟键鼠、无需 OCR。
- **纯 Rust 离线解码 `.pcapng` / `.pcap`**：解析系统自带 `pktmon` / `tcpdump` / Wireshark 录制的离线抓包文件，全区服 9 语种 100% 精准还原。
- **异环全 4 类卡池精准规则**：支持限定棋盘（90 抽必出 UP + 自动排除非抽数赠礼）、标准棋盘、弧盘研募（60/80 保底与 25/75 不歪率）、活动盲盒（突破 200 条留存上限）。
- **官方 9 语种 & 官方头像缓存**：一键切换 9 语种实时翻译已入库记录，按需缓存官方 256×256 角色/弧盘头像，支持字典包在线热更与 Excel / JSON / CSV 导出。

## 界面预览

| 浅色模式 | 抽卡明细（虚拟滚动 + 官方头像） | 离线导入与录制指引 |
| --- | --- | --- |
| ![浅色模式](./docs/images/dashboard-light.png) | ![抽卡明细](./docs/images/history-dark.png) | ![离线导入](./docs/images/import-dark.png) |

## 使用教程

从 [GitHub Releases](https://github.com/h-void/nte-gacha-export/releases) 下载对应系统安装包并打开，按以下步骤操作即可：

### 方式一：Windows 零驱动离线录制导入（推荐）
1. 正常登录《异环》并进入抽卡页面；**右键以管理员身份打开 PowerShell**，执行系统自带的 `pktmon`：
   ```powershell
   pktmon filter remove
   pktmon filter add -t UDP
   pktmon start --capture --comp nics --pkt-size 0 -f nte.etl
   ```
2. 切回游戏，依次打开并翻看想记录的卡池历史页（限定棋盘 / 标准棋盘 / 弧盘研募 / 活动盲盒）。
3. 翻完后切回 PowerShell 停止录制并转为 `.pcapng`（此时可以先关闭游戏）：
   ```powershell
   pktmon stop
   pktmon etl2pcap nte.etl --out nte.pcapng
   pktmon filter remove
   ```
4. 打开本工具，进入 **「导入记录」** 选择 `nte.pcapng`，即可离线解码并自动去重合并。

### 方式二：macOS / Linux / 路由器录制
```bash
tcpdump -i any udp -w nte.pcapng
# 在游戏内翻看历史页后按 Ctrl+C 停止，再将 nte.pcapng 导入本工具
```

### 方式三：导入社区已有 JSON 记录
- 进入 **「导入记录 → 选择 JSON 文件」**，直接兼容导入本工具原生备份、StarDB（`nte-history-export v1`）以及 `NTE_Gacha_Exporter v2.1`。

### 实用小贴士

- **新版本出了新角色/弧盘？** 进入 **「设置 → 字典包 → 在线检查并更新」** 即可一键热更（带 SHA-256 校验），并自动回填之前显示为未知 ID 的记录。
- **如何导出分享？** 进入 **「抽卡明细」**，点击右上角即可一键导出 **Excel (`.xlsx`) / JSON / CSV**；每次写入前自动保留最多 20 份滚动备份。
- **更多技术文档**：[架构设计](./docs/ARCHITECTURE.md) · [离线 PCAP 解码管线](./docs/PCAP_PIPELINE.md) · [数据规范](./docs/DATA_SCHEMA.md)

## 本地开发

需要 Node.js 24+、pnpm 12+、Rust（稳定版）：

```bash
pnpm install
pnpm tauri:dev      # 桌面端开发预览
pnpm check:all      # TS 7 / Oxlint / Oxfmt / Vitest 5 / Vite 8 / Rust 全工作区测试
python3 tools/sync-dict/sync_dict.py --from-github --out dict-pack  # 同步官方 9 语种字典与图标路径
```

## 致谢与声明

- 数据与协议兼容参考：[Waifus-Grace/NTE_Assets](https://github.com/Waifus-Grace/NTE_Assets)、[Anong0u0/NTE_Gacha_Exporter](https://github.com/Anong0u0/NTE_Gacha_Exporter)（MIT）、[StarDB](https://stardb.gg) / `Golumpa/nte-exporter`、[wuwa-gacha-export](https://github.com/h-void/wuwa-gacha-export)。
- 本项目为第三方开源工具，与 **幻塔工作室 / 完美世界游戏** 无关；仓库内不打包游戏图片资源，严格离线解析、零后台抓包/驱动/注入。Licensed under [MIT](./LICENSE)。
