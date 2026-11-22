<div align="center">
  <img src="./src/assets/app-icon.png" width="96" alt="NTE Gacha Export" />
  <h1>异环抽卡统计工具 (NTE Gacha Export)</h1>
  <p>纯本地离线的《异环》全区服抽卡统计与导出桌面端（Windows / macOS / Linux）</p>
  <p><strong>简体中文</strong> | <a href="./docs/README_EN.md">English</a></p>
</div>

![主界面深色模式](./docs/images/dashboard-dark.png)

## 亮点功能

- **离线解析 `.pcapng` / `.pcap` & 社区 JSON**：纯 Rust 解析系统自带 `pktmon` / `tcpdump` / Wireshark 录制的抓包文件，也兼容导入 StarDB 与 `NTE_Gacha_Exporter` 导出 JSON。
- **异环全 4 类卡池精准规则 & 分段统计**：支持限定棋盘（90 抽必出 UP + 自动排除非抽数赠礼）、标准棋盘、弧盘研募（60/80 保底与 25/75 不歪率）、活动盲盒（突破 200 条留存上限）；升级版保底分布柱状图支持 **粗/细步长切换、最欧/中位/最非统计、软保底标线与出货明细**，并结合官方 `dict-pack` 排期自动按**卡池/复刻期数（含双 UP 并行期与弧盘配对）或月份**分段统计，完整保留跨期继承保底。
- **多账号档案管理 & 备份一键恢复**：顶部多账号弹出切换，「设置」页内置完整账号新建/编辑/切换/安全删号管理；支持自动写前滚动备份、手动快照与**一键恢复**（恢复前自动留档防误覆盖，已删账号也可随时找回）。
- **高清分享长图 & 多格式导出**：离线 Canvas 2D 生成 **2x Retina 分享长图 PNG**（支持当前卡池 / 全卡池总览、暗/亮主题、UID 打码、保存 PNG 与复制图片），同时支持导出 **Excel (`.xlsx`) / JSON / CSV**。
- **官方 9 语种 & 官方头像缓存**：一键切换 9 语种实时翻译已入库记录，按需缓存官方 256×256 角色/弧盘头像，支持字典包 SHA-256 在线热更。

## 界面预览

| 浅色模式 | 分享长图导出（2x Retina） | 多账号档案与备份一键恢复 |
| --- | --- | --- |
| ![浅色模式](./docs/images/dashboard-light.png) | ![分享长图导出](./docs/images/share-card-modal.png) | ![多账号档案与备份恢复](./docs/images/settings-profiles-backups.png) |

| 抽卡明细（虚拟滚动 + 官方头像） | 离线导入与录制指引 |
| --- | --- |
| ![抽卡明细](./docs/images/history-dark.png) | ![离线导入](./docs/images/import-dark.png) |

## 使用教程

从 [GitHub Releases](https://github.com/h-void/nte-gacha-export/releases) 下载对应系统安装包并打开，按以下步骤操作即可：

### 方式一：Windows 自带 `pktmon` 录制导入（推荐）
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

- **新版本出了新角色/弧盘？** 进入 **「设置 → 官方全语种词典包 → 检查并在线更新词典」** 即可一键热更（带 SHA-256 校验），并自动回填之前显示为未知 ID 的记录。
- **多账号管理与误操作恢复**：点击顶部账号按钮可快速切换，进入 **「设置」** 即可新建/编辑/删除账号档案、手动创建备份快照、或从历史/删前备份一键恢复数据。
- **如何导出与晒图？** 在 **「统计总览」** 点击 **「生成分享长图」** 可保存/复制高清战绩长图（支持 UID 打码）；在 **「抽卡明细」** 右上角可一键导出 **Excel (`.xlsx`) / JSON / CSV**。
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
- 本项目为第三方开源工具，与 **幻塔工作室 / 完美世界游戏** 无关；仓库内不打包游戏图片资源。Licensed under [MIT](./LICENSE)。
