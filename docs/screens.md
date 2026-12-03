# Tài liệu Thiết kế Giao diện và Trải nghiệm Người dùng (UI/UX Screen Design Specification)

> **Dự án:** Ứng dụng Desktop Quản lý, Thực thi Lệnh và Terminal Đa nhiệm (Command Manager Desktop)  
> **Tài liệu tham chiếu:** [plan.md](./plan.md) | [checklist.md](./checklist.md)  
> **Nền tảng mục tiêu:** Tauri v2 (Rust Backend + Vite/TypeScript Frontend + SQLite WAL + PTY xterm.js + Dockview)

---

## 1. Nguyên tắc Thiết kế & Kiến trúc Giao diện Tổng thể

### 1.1. Triết lý Thiết kế (Design Principles)
1. **Developer-First & Information-Dense:** Giao diện tối ưu hóa cho lập trình viên, sysadmin và DevOps; mật độ thông tin cao nhưng gọn gàng, giảm thiểu các khoảng trống vô nghĩa, ưu tiên hiển thị trạng thái lệnh và luồng terminal.
2. **Trạng thái Trực quan Thời gian thực (Real-time Observability):** Mỗi lệnh và nhóm lệnh phải phản ánh tức thì trạng thái thực tế: *Idle / Ready*, *Running (kèm PID tạm & thời gian chạy)*, *Success (Exit code 0)*, *Failed (Exit code != 0)*, *Terminating*.
3. **Phân định Rõ ràng: Đóng Tab ≠ Hủy Tiến trình:** Thiết kế UI phải thể hiện rõ hợp đồng vòng đời: Đóng tab terminal chỉ ẩn giao diện hiển thị, tiến trình vẫn chạy ngầm trong backend. Nút "Stop" đỏ và hành động thoát ứng dụng mới kích hoạt quy trình Graceful Shutdown.
4. **Dark Mode Chủ đạo (Terminal Aesthetic):** Bảng màu tối chuẩn hiện đại (Slate/Zinc pha tím than), độ tương phản cao đạt chuẩn WCAG AA, phông chữ đơn cách (Monospace) chất lượng cao (JetBrains Mono / Fira Code) cho mọi chuỗi lệnh và màn hình terminal.
5. **Bảo vệ Vùng Tin cậy (Trusted Zone & Safe Fallback):** Các tác vụ đặc quyền (sửa chuỗi lệnh, nhập bản sao lưu đè DB, kích hoạt autostart) luôn có cờ cảnh báo rõ ràng và bước xác nhận an toàn.

---

### 1.2. Bố cục Khung Ứng dụng (App Shell Architecture)

Cấu trúc cửa sổ tuân thủ mô hình chuẩn của một Desktop IDE/Workstation hiện đại:

```
+-----------------------------------------------------------------------------------------------+
| [Icon] Command Manager v1.1.0        [Search Commands / Groups... Ctrl+K]      [_] [□] [X]    | <- Custom Titlebar
+-----------------------------------------------------------------------------------------------+
| NAV   | SUB-SIDEBAR       | MAIN WORKSPACE (Dockview Tabs & Content)                         |
| BAR   | (Groups / Tree)   |                                                                  |
| (64px)| (260px)           | +--------------------------------------------------------------+ |
|       |                   | | [Tab 1: API Server (PID: 1042)] [x] | [Tab 2: Web Dev] [x] | + | | <- Tab Bar
| [DSH] | > Active Sessions | +--------------------------------------------------------------+ |
| [CMD] |   ● Web Stack (2) | $ npm run dev -- --host                                        | |
| [GRP] |     ├─ vite (run) | VITE v5.4.2  ready in 280 ms                                   | |
| [LOG] |     └─ api  (run) | ➜  Local:   http://localhost:5173/                             | |
|       |                   | ➜  Network: http://192.168.1.15:5173/                          | |
|       | > Quick Launch    |                                                                | |
|       |   [▷ Run All]     |                                                                | |
|       |   [⏹ Stop All]    |                                                                | |
| ----- |                   |                                                                | |
| [SET] | [Autostart: ON]   |                                                                | |
+-----------------------------------------------------------------------------------------------+
| [STATUS BAR] ● 2 running | Ring Buffer: 420KB/2MB | SQLite: WAL | Single-Instance: Locked     |
+-----------------------------------------------------------------------------------------------+
```

* **Custom Titlebar (40px):** Tích hợp vùng kéo thả cửa sổ (`data-tauri-drag-region`), logo, thanh tìm kiếm nhanh toàn cục (Command Palette / Quick Jump `Ctrl+K`), nút thu nhỏ/phóng to/đóng với logic can thiệp sự kiện Close để thực hiện Graceful Shutdown.
* **Activity Bar / Nav Rail (60px):** Cố định bên trái với các biểu tượng điều hướng màn hình chính:
  * 🖥️ **Dashboard & Workspace (`/workspace`):** Không gian quản lý phiên chạy và Tabs Terminal.
  * ⚡ **Command Library (`/commands`):** Thư viện lệnh, cấu hình argv/shell.
  * 🧩 **Command Templates (`/templates`):** Thư viện mẫu lệnh có tham số (`{{param}}`), tạo preset và xem trước lệnh.
  * 🌐 **SSH Servers (`/servers`):** Danh sách máy chủ SSH, mở terminal từ xa và trình quản lý file trên server (SCR-07, SCR-08).
  * 📁 **Groups & Workflows (`/groups`):** Quản lý nhóm lệnh và thứ tự thực thi (`execution_order`).
  * 📜 **Session History & Logs (`/history`):** Lịch sử các `run_session` và sự kiện `run_event`.
  * ⚙️ **Settings & Backup (`/settings`):** Cấu hình Autostart, dung lượng Buffer, Sao lưu & Khôi phục SQLite.
* **Side Panel (Collapsible 260px):** Hiển thị danh sách ngữ cảnh tùy thuộc vào màn hình được chọn (ví dụ: Cây nhóm lệnh và trạng thái phiên chạy ở Workspace).
* **Main Content Area (Fluid):** Khu vực hiển thị linh hoạt với Dockview (hỗ trợ tab đa nhiệm và tương lai chia lưới Split View).
* **Global Status Bar (28px):** Thanh trạng thái kỹ thuật chân trang: số lượng tiến trình đang chạy, dung lượng ring buffer đang chiếm dụng, trạng thái kết nối SQLite WAL, cờ Autostart.

---

## 2. Bản đồ Màn hình & Cấu trúc Điều hướng (Screen Sitemap)

```mermaid
graph TD
    App[Command Manager Desktop App] --> Titlebar[Global Titlebar & Command Palette Ctrl+K]
    App --> MainShell[Main Shell Navigation]

    MainShell --> SCR01[SCR-01: Terminal Workspace & Execution Dashboard]
    MainShell --> SCR02[SCR-02: Command Library - Danh mục Lệnh]
    MainShell --> SCR06[SCR-06: Command Templates - Thư viện Mẫu Lệnh]
    MainShell --> SCR07[SCR-07: SSH Servers - Quản lý Máy chủ SSH]
    MainShell --> SCR03[SCR-03: Command Groups & Workflow Sequencer]
    MainShell --> SCR09[SCR-09: Agent Studio - Điều phối Đa Agent]
    MainShell --> SCR04[SCR-04: Session History & Run Event Logs]
    MainShell --> SCR05[SCR-05: System Settings, Backup & Restore]

    SCR01 --> MOD01[MOD-01: Quick Process Stop / Terminate Modal]
    SCR01 --> DOCK01[Dockview Tab Controller & Reattach Buffer View]
    DOCK01 --> MOD14[MOD-14: Rename Manual Terminal Modal - Hộp thoại Đổi tên Terminal Thủ công]
    DOCK01 --> SCR08[SCR-08: Files Pane & Kéo Thả Truyền File]
    SCR08 --> MOD20[MOD-20: Transfer Conflict - Xung đột Tệp]
    SCR08 --> XFER[Ngăn Transfers - Hàng đợi Truyền File]

    SCR07 --> MOD17[MOD-17: SSH Host Editor - Thêm/Sửa Máy chủ]
    SCR07 --> DOCK01

    SCR02 --> MOD02[MOD-02: Command Editor Modal - Create/Edit is_shell]
    SCR02 --> MOD03[MOD-03: Delete Command Confirmation Modal]

    SCR06 --> MOD10[MOD-10: Template Run & Preset Selector Modal]
    SCR06 --> MOD11[MOD-11: Template Editor & Parameter Spec Modal]

    SCR09 --> MOD21[MOD-21: New Agent Run - Lượt Chạy Mới]
    SCR09 --> MOD22[MOD-22: Plan Gate - Duyệt Thiết kế & Kế hoạch]
    SCR09 --> MOD23[MOD-23: Merge Gate - Duyệt Merge]
    SCR09 --> DOCK01

    SCR03 --> MOD04[MOD-04: Group Composer & Execution Order Sequencer]
    SCR03 --> MOD05[MOD-05: Autostart Toggle Warning Modal]

    SCR04 --> MOD06[MOD-06: Run Event Diagnostic Drawer - PID & Exit Code]

    SCR05 --> MOD07[MOD-07: Backup Export Verification Modal]
    SCR05 --> MOD08[MOD-08: Restore Database Wizard & Rollback Protection]
    SCR05 --> KEYS[SCR-05 Tab Phím Tắt - Keyboard Shortcuts Editor]
    KEYS --> MOD16[MOD-16: Keybinding Capture Modal - Ghi Phím Tắt]
    
    App --> MOD09[MOD-09: Graceful Shutdown Progress Overlay]
    App --> MOD12[MOD-12: Single-Instance Alert Toast]
    App --> MOD13[MOD-13: Privileged Action & Confirmation Modal - ConfirmDialog]
    App --> MOD15[MOD-15: Interactive Prompt & Quick Input Modal - PromptDialog]
    App --> MOD18[MOD-18: SSH Host Key Verification]
    App --> MOD19[MOD-19: SSH Auth Prompt - Mật khẩu / Passphrase / OTP]
```

---

## 3. Thiết kế Chi tiết Từng Màn hình (Screen Specifications)

---

### Màn hình 1: SCR-01 — Terminal Workspace & Execution Dashboard (Tilix-Style Tiling Architecture)

> **Chi tiết thiết kế kiến trúc nâng cao:** Xem toàn bộ đặc tả giải thuật cây nhị phân, cấu trúc dữ liệu và ma trận phím tắt tại [docs/tilix-tiling-spec.md](./tilix-tiling-spec.md).

#### 1. Mục đích & Vai trò
Màn hình trung tâm điều hành hàng ngày của lập trình viên và kỹ sư hệ thống. Cho phép kích hoạt chạy theo nhóm hoặc từng lệnh riêng lẻ, giám sát trực quan các terminal PTY, xem log đầu ra gần đây từ ring buffer và kiểm soát vòng đời tiến trình. 

Đặc biệt, hệ thống kế thừa triết lý phân chia không gian tối ưu từ **Tilix Tiling Terminal Emulator**:
1. **Kiến trúc Chia Lát Gạch Tự Do (Recursive Binary Tree Tiling):** Vượt qua giới hạn chia 2 khung cứng nhắc (Dual-Pane A/B), cho phép chia đệ quy vô hạn cấp (Split Right `Ctrl+Alt+R`, Split Down `Ctrl+Alt+D`), dễ dàng tạo bố cục 3 panel (1 chính + 2 phụ), lưới 4 panel (2x2 Grid), hoặc 3 cột song song.
2. **Quản lý Đa Phiên Làm Việc (Multi-Workspace Sessions & Sessions Drawer):** Tổ chức các luồng công việc thành các Session độc lập (vd: Session "Web Dev", Session "Docker Cluster", Session "Monitoring").
3. **Mini-Headerbar Trên Từng Panel (Per-Pane Chrome - 28px):** Mỗi ô terminal sở hữu một header nhỏ tích hợp chỉ báo trạng thái tiến trình, tiêu đề động (OSC 0/2), huy hiệu PID, và các nút thao tác nhanh: Chia Phải, Chia Dưới, Phóng To (Zoom 100%), Đồng Bộ Phím (Sync), Dừng và Đóng.
4. **Thu Phóng Tức Thì (Pane Zoom / Maximize - Ctrl+Shift+Z):** Cho phép 1 panel mở rộng chiếm 100% diện tích workspace để soi log mà không làm hỏng cấu trúc cây tiling đã dựng.
5. **Đồng Bộ Bàn Phím Đa Nhiệm (Synchronized Keystroke Broadcasting):** Phát sóng cùng lúc nội dung gõ phím tới tất cả các terminal trong Session hoặc theo nhóm màu (Group), lý tưởng cho quản trị cụm máy chủ và container.
6. **Thư Viện Bố Cục Mẫu (Layout Presets):** 1-click kích hoạt ngay các layout quen thuộc: Single, 2 Cột, 2 Hàng, 2x2 Grid, 1 Lớn + 2 Nhỏ (1+2 Tiled), 3 Cột, hoặc lưu layout tùy biến.

#### 2. Wireframe Chi tiết

##### 2.1. Wireframe Chế độ Tilix Tiling N-Panes (Bố cục 1 Lớn + 2 Nhỏ & Thanh Sessions Drawer)

```
+-------------------------------------------------------------------------------------------------------------------------+
| [=] Workspace   | Phiên: Dev Stack (Started 14:20:05)   [⚡ 3 Ngầm] [Layout: ⊞ 1+2 ▾] [🔗 Sync: Session] [⏹ Stop All]   |
+-----------------+-------------------------------------------------------------------------------------------------------+
| SESSIONS DRAWER | KHUNG CHÍNH (PANE 1 - Active Focus)       | KHUNG PHỤ 1 (PANE 2 - Top Right)                          |
| ≡ SESSIONS  [+] | [●] api-server · PID 3102  ~/repo/api     | [●] vite-dev · PID 4091  [🔗 SYNC]  ~/repo/web            |
|-----------------| [◫ Chia Phải] [⬒ Chia Dưới] [🗖 Zoom] [✕] | [◫ Chia Phải] [⬒ Chia Dưới] [🗖 Zoom] [✕]                 |
| v Dev Stack (3) |-------------------------------------------+-----------------------------------------------------------|
|   [⊞ 1+2 Tiled] | [NestFactory] Starting Nest application.. | VITE v5.4.2 ready in 280 ms                               |
|   ● 3 running   | [RoutesResolver] AppController {/api}:    | ➜ Local:   http://localhost:5173/                         |
|                 |   Mapped {/api/v1/commands, GET} +2ms     | ➜ Network: http://192.168.1.15:5173/                      |
| > Docker Infra  | [HTTP] 10:14:08 GET /api/v1/health 200 OK |=================== SASH PHÂN CÁCH NGANG (ROW-RESIZE) =====|
|   [◫ 2 Cột Dọc] | ➜ cm-api git:(main) $                     | KHUNG PHỤ 2 (PANE 3 - Bottom Right)                       |
|   ● 1 running   |                                           | [●] worker-daemon · PID 4120  [🔗 SYNC]  ~/repo           |
|                 |                                           | [◫ Chia Phải] [⬒ Chia Dưới] [🗖 Zoom] [✕]                 |
| > Production    |                                           |-----------------------------------------------------------|
|   [⊞ 2x2 Grid]  |                                           | 1:M 28 Sep 10:15:01 * Ready to accept Redis connections   |
|   ○ Inactive    | <==== Viền Active Focus tím #744791 ====> | [WorkerEngine] Heartbeat acknowledged (queue: 0)          |
+-----------------+-------------------------------------------+-----------------------------------------------------------+
| Active: 3 panes | Ring Buffer: 680KB/2MB | Tiling: 1+2 Main/Sub | Sync: 2 Panes Linked | Shortcuts: Ctrl+Alt+R / D / S     |
+-------------------------------------------------------------------------------------------------------------------------+
```

##### 2.2. Wireframe Bố cục Lưới 4 Ô Cân Xứng (2x2 Grid Layout Mode)

```
+----------------------------------------------------------------------------------------------------+
| [=] Workspace   | Phiên: Microservices Cluster [Layout: ⊞ 2x2 Grid] [🔗 Sync: Off]   [⏹ Stop All]  |
+-----------------+-------------------------------------------------+--------------------------------+
| GROUPS / SESS   | PANEL 1: auth-service (PID: 3201)               | PANEL 2: billing-api (PID: 3205)|
| Search..        | [◫][⬒][🗖][✕] ~/repo/auth                        | [◫][⬒][🗖][✕] ~/repo/billing    |
| v Services (4)  |-------------------------------------------------+--------------------------------|
|   ● auth        | [AuthService] Initialized JWT public keys       | [Billing] Stripe webhook ready |
|   ● billing     | ➜ listening on :4001                            | ➜ listening on :4002           |
|   ● notifications========================= SASH NGANG (50%) =======================================|
|   ● analytics   | PANEL 3: notifications (PID: 3210)              | PANEL 4: analytics (PID: 3218) |
|                 | [◫][⬒][🗖][✕] ~/repo/notify                      | [◫][⬒][🗖][✕] ~/repo/analytics  |
|                 |-------------------------------------------------+--------------------------------|
|                 | [RabbitMQ] Channel connected: 'email_queue'     | [ClickHouse] Sink buffer 1024  |
|                 | ➜ listening on :4003                            | ➜ streaming telemetry to OLAP  |
+-----------------+-------------------------------------------------+--------------------------------+
```

##### 2.3. Wireframe Chế độ Thu Phóng Toàn Màn hình (Pane Zoom / Maximize State - Ctrl+Shift+Z)

```
+----------------------------------------------------------------------------------------------------+
| [=] Workspace   | Phiên: Dev Stack   [🗗 ĐANG ZOOM PANEL: api-server] [Ctrl+Shift+Z để khôi phục]  |
+-----------------+----------------------------------------------------------------------------------+
| SESSIONS DRAWER | PANEL 1: api-server (PID: 3102) - PHÓNG TO 100% DIỆN TÍCH      [🗗 Thu nhỏ] [⏹] [✕]|
| ≡ SESSIONS      | [● Running] · ttys004 · ~/repo/api · Kích thước viewport: 180x48                 |
|-----------------|----------------------------------------------------------------------------------+
| v Dev Stack (3) | [NestFactory] Starting Nest application...                                       |
|   [ZOOM ACTIVE] | [InstanceLoader] DatabaseModule dependencies initialized +36ms                   |
|   ● 3 running   | [DB] Connected to PostgreSQL pool (host: 127.0.0.1:5432, db: cm_dev, pool: 10)   |
|                 | [RoutesResolver] CommandController {/api/v1/commands}:                           |
|                 |   Mapped {/api/v1/commands, GET} route +2ms                                      |
|                 |   Mapped {/api/v1/commands/run, POST} route +1ms                                 |
|                 |   Mapped {/api/v1/health, GET} route +1ms                                        |
|                 | [Nest] application successfully started on port 3000                             |
|                 | [HTTP] 10:14:08.922 GET /api/v1/health 200 OK (2.1ms - 48 bytes)                 |
|                 | [HTTP] 10:14:12.304 POST /api/v1/commands/run 201 Created (14.2ms)              |
|                 | ➜ cm-api git:(main) $ _                                                          |
+-----------------+----------------------------------------------------------------------------------+
| Zoomed: 1 pane  | Bố cục gốc (1+2 Tiled) được bảo toàn trong bộ nhớ; bấm Ctrl+Shift+Z để trở lại    |
+----------------------------------------------------------------------------------------------------+
```

##### 2.4. Wireframe Bố Cục Thanh Bên Kèm Section Quick Access (Dual-Section Sidebar Wireframe)===== THANH PHÂN CÁCH SASH NGANG (KÉO CHUỘT / RESIZABLE) ========|
|                 | KHUNG DƯỚI (PANE B)                                                              |
|                 | [● bash-interactive-test] [x]  [+]                          [Actions: ⎚ | ⏹]     |
|                 |----------------------------------------------------------------------------------+
|                 | $ curl -X POST http://localhost:4000/api/v1/test-event                           |
|                 | {"success":true,"queued":1,"timestamp":"2026-09-28T10:15:05Z"}                   |
|                 | $ _                                                                              |
+-----------------+----------------------------------------------------------------------------------+
| Active: 2 panes | Pane A: 136x18 (Top)                          | Pane B: 136x14 (Bottom)          |
+----------------------------------------------------------------------------------------------------+
```

##### 2.4. Wireframe Bố Cục Thanh Bên Kèm Section Quick Access (Dual-Section Sidebar Wireframe)

```
+---------------------------+
| ≡ NHÓM LỆNH & PHIÊN   [⟳] |   <- header danh mục nhóm lệnh
|---------------------------|
| v Web Platform            |
|   [▷] [⏹] [Aut]           |
|   ● 01. db-init           |   Section 1: GroupTree (cuộn riêng)
|   ● 02. backend           |
| > Microservices           |
| > Standalone              |
|===========================|   <- sash kéo được (row-resize), nháy đúp = 50:50
| ⚡ QUICK ACCESS  (5)   [⌄] |   <- header section 2, [⌄] thu gọn / mở rộng
| → Terminal 2 · Khung A     |   <- chỉ báo terminal đích (§3.5)
| [🔍 Lọc...]               |   <- chỉ hiện khi có > 8 item
|---------------------------|
| Git Status        [▷][⎘]  |
|   git status -sb          |
| Docker PS         [▷][⎘]  |   Section 2: danh sách Quick Access (cuộn riêng)
|   docker ps --format ...  |
| Tail API log  ⚠   [▷][⎘]  |
|   tail -f logs/api.log    |
+---------------------------+
```

#### 3. Các Thành phần Giao diện & Data Binding
* **Left Sub-Sidebar: Execution Explorer (Tree View) & Quick Access Panel:**
  * **Cấu trúc 2 Section Dọc:** Thanh bên được chia dọc thành 2 section độc lập bằng thanh phân cách co giãn (Resizable Sash):
    * **Section 1 (Top - GroupTree):** Cây phân cấp nhóm lệnh (`command_group` -> `group_membership` -> `command_definition`), số thứ tự `execution_order` (`01.`, `02.`), trạng thái tiến trình (Idle, Starting, Running, Completed, Failed) và nút điều khiển nhanh nhóm (`[▷]` Play, `[⏹]` Stop).
    * **Thanh Phân Cách Sash Ngang (Row Splitter):** Cho phép kéo thả chuột để điều chỉnh tỉ lệ chiều cao giữa GroupTree và QuickAccessPanel (`cursor: row-resize`). Ràng buộc tối thiểu `min-height: 120px` cho mỗi section. Thao tác nháy đúp (`dblclick`) lập tức khôi phục tỉ lệ cân bằng chuẩn **50:50**. Trạng thái tỉ lệ và thu gọn được lưu vào `localStorage` (`cm_quick_access_ratio_v1`, `cm_quick_access_collapsed_v1`).
    * **Section 2 (Bottom - Quick Access Panel):** Danh sách các lệnh đã được bật cờ `quick_access`, hỗ trợ gửi chuỗi thực thi trực tiếp vào terminal đang focus mà không cần mở tab PTY riêng.
  * **Các Thành Phần Của Quick Access Panel:**
    * **Header Panel:** Tiêu đề `⚡ QUICK ACCESS`, huy hiệu đếm số lượng lệnh `(N)`, và nút toggle thu gọn/mở rộng `[⌄]`. Khi thu gọn, Section 2 co lại thành header thanh mảnh (28px), Section 1 chiếm trọn không gian còn lại.
    * **Chỉ Báo Terminal Đích (Target Terminal Indicator):** Hiển thị nhãn realtime `→ <tên tab> · Khung A/B` (sử dụng `tabLabel()`, phản ánh tiêu đề chương trình như `→ ✳ Claude Code · Khung A`). Khi tab đích đang bận chạy chương trình (`shellPhase = running`), hiển thị thêm `· đang bận`. Khi tab đích đã kết thúc tiến trình, hiển thị màu cảnh báo `(đã dừng)`.
    * **Thanh Lọc Nhanh (Filter Input):** Ô tìm kiếm `[🔍 Lọc...]` tự động kích hoạt hiển thị khi số lượng lệnh ghim Quick Access vượt quá 8 item.
    * **Quick Access Item Card:**
      * **Dòng 1:** Tên lệnh (`name`, chống tràn `text-overflow: ellipsis`), huy hiệu cảnh báo `⚠` nếu có độ lệch môi trường shell hoặc lệnh đa dòng trên shell thiếu bracketed paste, và 2 nút icon hành động:
        - `[▷]` **Run (`Play`):** Dán chuỗi lệnh vào terminal đích và gửi Enter thực thi ngay. Nếu dòng lệnh đang có chữ dở và con trỏ ở cuối dòng, hệ thống tự xóa dòng cũ bằng ký tự DEL rồi dán và chạy; nếu con trỏ ở giữa dòng, hệ thống chặn gửi và hiện toast nhắc nhở an toàn.
        - `[⎘]` **Paste (`ClipboardPaste`):** Chỉ dán chuỗi lệnh vào vị trí con trỏ của terminal đích mà không gửi Enter, cho phép người dùng kiểm tra và chỉnh sửa trước khi chạy.
      * **Dòng 2:** Chuỗi thực thi (`execution_string`) hiển thị dạng code monospace thu nhỏ 1 dòng; nếu lệnh có nhiều dòng, hiển thị dòng đầu kèm badge `↵ +N`.
      * **Tương tác Nháy Đúp (`dblclick`):** Nháy đúp vào item tương đương thao tác **Paste** an toàn.
      * **Tooltip & Khả Năng Tiếp Cận (`aria-label`):** Nêu rõ hành động và tên terminal đích, ví dụ: *"Run: Chạy 'Git Status' trong Terminal 1 · Khung A"*.
  * **Quy Tắc Hiển Thị Động Của Quick Access Panel:**
    * **Khi không có terminal đích:** (Workspace chưa mở tab nào, hoặc ở chế độ Split mà khung active đang trống): Section 2 và thanh phân cách sash **ẩn hoàn toàn**, GroupTree tự động giãn 100% chiều cao thanh bên.
    * **Empty State:** Khi chưa có lệnh nào được bật Quick Access, hiển thị giao diện rỗng gồm icon `Zap`, thông điệp *"Chưa có lệnh Quick Access. Bật switch ⚡ trong màn Lệnh"* và nút bấm `[Mở màn Lệnh]` điều hướng sang `/commands`.
    * **Trạng thái Tiến trình Đích Dừng:** Nếu tab đích đã dừng tiến trình, section vẫn hiển thị để theo dõi nhưng 2 nút Run và Paste chuyển sang trạng thái disabled kèm tooltip lý do.
* **Top Status Strip & Background Processes Button:**
  * Thẻ chỉ báo **`[⚡ 2 Ngầm]` / `[Active Daemons]`**: Cho biết số lượng tiến trình PTY đang chạy ngầm trong kernel backend Rust.
  * Click vào nút để bật/tắt **Menu Quản lý Tiến trình Chạy ngầm (Background Processes Manager Panel / Popover)**.
* **Menu Quản lý Tiến trình Chạy Ngầm (Background Processes Panel / Modal):**
  * **Header Panel:** Tiêu đề *"Tiến trình đang chạy ngầm (Active Daemons)"*, tổng số tiến trình active, nút **"Dừng Tất Cả Ngầm"** (Stop All Daemons) và nút đóng menu (Esc).
  * **Thanh Tiêu Đề Cột (List Column Headers):** Hiển thị 3 cột phân định thẳng hàng: `TIẾN TRÌNH / TÊN`, `TRẠNG THÁI TAB & BỘ NHỚ`, `THAO TÁC`.
  * **Danh sách tiến trình ngầm (Daemon List Items) - Bố cục 3 cột cố định, không rớt dòng:**
    * **Cột 1 - Định danh & Tên:** Dot trạng thái hoạt động (active running pulse); Huy hiệu phân loại (`[Terminal]` màu tím PTY vs `[Lệnh]` màu xanh command); Tên hiển thị đầy đủ (hiển thị tên tùy biến đã đổi, ví dụ `Dev Server`, hoặc `Terminal (POWERSHELL)` nếu là mặc định, với cơ chế chống rớt dòng `text-overflow: ellipsis`); Dòng meta hiển thị `#commandId`, `PID` và loại shell.
    * **Cột 2 - Trạng thái Tab & Bộ nhớ Ring Buffer:** Căn lề thẳng hàng tuyệt đối trên toàn bộ danh sách; Huy hiệu trạng thái UI Tab (**`[👁️ Tab đang hiển thị]`** màu xanh blue Attached hoặc **`[👁️‍🗨️ Tab đang ẩn (Detached)]`** màu vàng cam khi đóng ẩn tab); Dòng telemetry hiển thị dung lượng bộ đệm Ring Buffer (ví dụ `Buffer: 118 B · Running`).
    * **Cột 3 - Thao tác Hành động trực tiếp:** Nút **`[👁️ Mở lại Tab / Focus Tab]`** (khôi phục tab trên Dockview kèm tên tùy biến; khi ở chế độ Split Mode có tùy chọn mở vào Pane A hoặc Pane B); nút **`[📜 Xem Log]`** (mở drawer Ring Buffer); nút **`[⏹ Dừng]`** (SIGTERM); nút **`[💀 Force Kill]`** (SIGKILL).
* **Main Area: Chế độ Tilix Tiling Terminal Workspace (Recursive Binary Tree & Multi-Session PTY):**
  * **Kiến trúc Cây Nhị phân Đệ quy (Recursive Binary Tree Tiling Engine):**
    - Thay thế mô hình 2 pane tĩnh bằng cấu trúc cây đệ quy `TilingNode` (chi tiết tại [docs/tilix-tiling-spec.md](./tilix-tiling-spec.md)).
    - Mỗi Session quản lý một cây layout độc lập, hỗ trợ chia đôi N lần theo chiều ngang hoặc dọc.
    - Hỗ trợ thêm/bớt panel linh hoạt: khi chia đôi (Split Right `Ctrl+Alt+R` hoặc Split Down `Ctrl+Alt+D`), panel mới được chèn làm nhánh con kề cạnh; khi đóng panel (`[✕]` hoặc `Ctrl+Shift+W`), không gian được tự động hoàn lại cho sibling node kề cạnh.
  * **Thanh Công Cụ Workspace & Layout Presets Toolbar:**
    - **Menu Layout Presets (Bố cục Mẫu):**
      - `[◻] Single Pane` (100% diện tích).
      - `[◫] 2 Columns` (50:50 trái - phải).
      - `[⬒] 2 Rows` (50:50 trên - dưới).
      - `[⊞] 2x2 Grid` (4 ô vuông đối xứng).
      - `[◨] 1+2 Tiled` (1 panel chính 60% bên trái + 2 panel phụ xếp tầng bên phải).
      - `[⬓] 1 Top Main + 2 Bottom` (1 panel chính nằm trên, 2 panel phụ nằm dưới).
      - `[⚏] 3 Columns` (3 cột song song 33:33:33).
      - `[💾] Lưu Layout Thành Mẫu Mới...`: Lưu cấu trúc phân nhánh hiện tại vào danh sách preset.
    - **Bộ Điều Khiển Phát Sóng Gõ Phím Đồng Bộ (Synchronized Input Broadcast):**
      - Toggle switch: `Off` | `Session` | `Group`.
      - Khi bật `Session` hoặc `Group`, bất kỳ ký tự nào gõ vào panel đang active sẽ được phát sóng đồng thời qua IPC stdin tới tất cả các terminal liên kết.
      - Panel đang được liên kết hiển thị viền phát xung và huy hiệu `[🔗 SYNC]` màu tím/xanh nổi bật.
    - **Nút Batch Action:** `[▷ Chạy lại cả Session]`, `[⏹ Dừng cả Session]`.
  * **Mini-Headerbar Trên Từng Terminal Panel (28px Per-Pane Chrome):**
    - Nằm ngay trên đỉnh mỗi terminal viewport, trang bị đầy đủ controls cục bộ:
      - Dot trạng thái hoạt động: 🟢 Running, 🟡 Starting, ⚪ Exited, 🔴 Failed.
      - Tên terminal tùy biến (hỗ trợ nháy đúp đổi tên MOD-14) và tiêu đề chương trình (OSC 0/2).
      - Huy hiệu PID và thư mục CWD hiện tại.
      - Huy hiệu `[🔗 SYNC]` khi đang ở chế độ gõ phím đồng bộ.
      - Cụm nút thao tác nhanh:
        - `[◫]` Split Right (Chia sang phải).
        - `[⬒]` Split Down (Chia xuống dưới).
        - `[🗖]` Zoom / Maximize (Phóng to 100% / Khôi phục layout cũ bằng `Ctrl+Shift+Z`).
        - `[🔄]` Reattach Buffer (Xả lại 1MB/2MB log từ ring buffer).
        - `[⎚]` Clear (Xóa màn hình xterm cục bộ).
        - `[⏹]` Stop Process (Gửi SIGTERM).
        - `[✕]` Close Pane (Thu hồi panel khỏi cây nhị phân, tiến trình vẫn chạy ngầm nếu là daemon).
  * **Thanh Phân Cách Điều Chỉnh Kích Thước Đa Trục (Interactive Multi-Axis Resizable Sashes):**
    - Phân bố dọc và ngang giữa các panel kề nhau.
    - Độ dày 5px, hover/drag chuyển sang màu chủ đạo `--primary: #744791` kèm hiệu ứng glow.
    - Con trỏ tự động chuyển `col-resize` hoặc `row-resize`.
    - Ràng buộc an toàn: Tối thiểu `min-width: 200px` và `min-height: 120px` mỗi ô terminal để tránh co rút xterm.js.
    - Nháy đúp (`dblclick`) vào thanh sash bất kỳ lập tức cân bằng lại 2 panel con về tỉ lệ chuẩn **50:50**.
  * **Cơ Chế Thu Phóng Tức Thì (Pane Zoom / Maximize):**
    - Cho phép lập trình viên tập trung quan sát log của 1 panel duy nhất trong chốc lát mà không cần đóng các panel khác.
    - Khi Zoom được kích hoạt, layout cây nhị phân được "đóng băng" (freeze) trong bộ nhớ, viewport được mở rộng 100% diện tích workspace.
    - Nhấn `Ctrl+Shift+Z` lần nữa sẽ "giải đông" (unfreeze) và trả lại chính xác vị trí, kích thước dòng cột ban đầu.
  * **Thanh Quản Lý Phiên Làm Việc (Sessions Drawer / Sidebar):**
    - Cho phép tạo nhiều Phiên làm việc (Sessions), mỗi phiên có 1 cây tiling layout riêng.
    - Hiển thị danh sách card kèm sơ đồ thu nhỏ (mini layout thumbnail), số lượng terminal đang chạy.
    - Chuyển đổi qua lại giữa các Session mượt mà bằng phím tắt `Ctrl+PageUp` / `Ctrl+PageDown`.
  * **Cơ Chế Đồng Bộ Kernel PTY & FitAddon Độc Lập:**
    - Mỗi `XtermPane` trong từng ô panel sở hữu một instance `ResizeObserver` độc lập.
    - Khi kéo bất kỳ thanh sash nào hoặc đổi kích thước cửa sổ app:
      - Từng instance xterm gọi `fitAddon.fit()` theo kích thước pixel thực tế của ô panel đó.
      - Backend Rust nhận sự kiện `pty_resize({ commandId, cols, rows })` và cập nhật kích thước terminal kernel.
      - Đảm bảo các giao diện tương tác CLI (như `htop`, `vim`, `nano`, các bảng log kẻ khung) tự động vẽ lại vừa khít với kích thước của từng Pane mà không bị vỡ chữ hay lệch hàng.

#### 4. Các Trạng thái Giao diện (UI States)
* **Single View State:** Chế độ 1 khung mặc định. Toàn bộ các tab nằm chung trên một Tab Strip duy nhất chiếm 100% chiều rộng.
* **Split Horizontal State (Left | Right):** Chia đôi theo chiều dọc. Hai khung Pane A và Pane B hiển thị song song trái-phải, ngăn cách bởi thanh Sash dọc.
* **Split Vertical State (Top / Bottom):** Chia đôi theo chiều ngang. Hai khung hiển thị trên-dưới, ngăn cách bởi thanh Sash ngang.
* **Sash Dragging State:** Trạng thái người dùng đang nhấn giữ chuột kéo thanh phân cách. Cả 2 viewport terminal hiển thị lớp phủ trong suốt (transparent pointer-events guard) để việc kéo chuột không bị chặn bởi iframe hoặc canvas xterm, con trỏ giữ nguyên dạng `col-resize` hoặc `row-resize`.
* **Cross-Pane Dragging State:** Trạng thái đang kéo một tab bay qua ranh giới giữa 2 khung. Tab Strip của khung đích hiển thị vạch placeholder đánh dấu vị trí sẽ chèn vào.
* **Empty State:** Chưa có nhóm hoặc lệnh nào chạy: Hiển thị minh họa đồ họa, thông điệp *"Không có phiên chạy nào đang mở. Chọn một nhóm lệnh từ danh sách bên trái hoặc nhấn Play để bắt đầu"*.
* **Reattaching State:** Khi người dùng mở lại một tab đã bị đóng trước đó: Hiển thị spinner nhẹ *"Đang kết nối lại PTY & xả dữ liệu từ bộ nhớ đệm..."* trước khi xterm render lại nội dung.
* **Process Exit State:** Khi tiến trình kết thúc (dù thành công hay thất bại), xterm vẫn giữ nguyên nội dung kèm một thông báo thanh mảnh ở góc trên terminal: `[Process exited with code 0 - Press Enter or Click Restart to rerun]`.

---

### Màn hình 2: SCR-02 — Quản lý Thư viện Lệnh (Command Library)

#### 1. Mục đích & Vai trò
Nơi định nghĩa, cấu hình và quản trị toàn bộ các câu lệnh độc lập (`command_definition`). Quản lý cách thức thực thi rõ ràng: Chạy trực tiếp qua mảng đối số (argv) hay qua vỏ lệnh (shell), bảo vệ tính toàn vẹn của chuỗi thực thi.

#### 2. Wireframe Chi tiết

```
+----------------------------------------------------------------------------------------------------------+
| [=] Command Library   [🔍 Search...]   [Filter: All / Shell / Argv / ⚡ Quick Access]   [+ Tạo Lệnh Mới]   |
+----------------------------------------------------------------------------------------------------------+
| TÊN LỆNH           | KIỂU THỰC THI | CHUỖI LỆNH                        | NHÓM         | ⚡ QUICK | HÀNH ĐỘNG     |
|--------------------+---------------+-----------------------------------+--------------+----------+---------------|
| Git Status         | [Shell: zsh]  | git status -sb                    | (Chưa gán)   |  [●━]    | [▷] [✎] [⧉] [🗑] |
| Vite Frontend Dev  | [Shell: bash] | pnpm --filter web dev --port 3000 | Web Platform |  [━○]    | [▷] [✎] [⧉] [🗑] |
| Docker PS          | [Direct Argv] | docker ps --format "{{.Names}}"   | Infra        |  [●━]    | [▷] [✎] [⧉] [🗑] |
+----------------------------------------------------------------------------------------------------------+
| Tổng cộng: 14 lệnh | 8 Shell | 6 Argv | ⚡ 5 Quick Access                                                   |
+----------------------------------------------------------------------------------------------------------+
```

#### 3. Bảng Dữ liệu & Quy cách Thao tác
* **Các cột hiển thị:**
  1. **Tên Lệnh (`name`):** Nhãn gợi nhớ thân thiện (ví dụ: `Vite Frontend Dev`).
  2. **Kiểu Thực thi (`is_shell`):** Badge trực quan:
     * 🟩 `Direct Argv`: Phân tách argv tường minh, an toàn, không chạy qua trung gian shell.
     * 🟨 `Shell (bash/sh)`: Chạy qua shell hệ thống để hỗ trợ piping (`|`), redirect (`>`), biến môi trường (`$VAR`).
  3. **Chuỗi Lệnh (`execution_string`):** Hiển thị dạng code mono block có truncate kèm nút "Copy".
  4. **Nhóm thuộc về:** Liệt kê các nhóm lệnh đang chứa command này (từ bảng `group_membership`).
  5. **Quick Access (`quick_access`):**
     * Switch toggle bật/tắt trực tiếp trên từng dòng table row, có hiệu lực ngay lập tức qua IPC `commands_set_quick_access(id, enabled, confirmed: true)`.
     * Switch hiển thị trạng thái loading spinner / disabled trong lúc chờ backend xác nhận; nếu gặp sự cố sẽ tự động hoàn nguyên (rollback) về trạng thái cũ và kích hoạt Toast cảnh báo lỗi.
     * Tooltip switch: *"Hiện lệnh này trong mục Quick Access ở màn Terminal"*.
  6. **Hành động (Action Buttons):**
     * `[▷]` Chạy ngay lập tức (mở sang Workspace).
     * `[✎]` Chỉnh sửa (mở Modal MOD-02).
     * `[⧉]` Nhân bản lệnh (Duplicate).
     * `[🗑]` Xóa lệnh (Yêu cầu xác nhận an toàn MOD-03).
* **Bộ Lọc Nhanh & Thống Kê Thanh Điều Hướng:**
  * **Bộ lọc `⚡ Quick Access`:** Bổ sung tab filter nhanh `⚡ Quick Access` vào cụm tab `All` / `Shell` / `Argv`, cho phép lọc ngay lập tức các lệnh đang được gắn cờ.
  * **Chỉ số Telemetry Footer:** Hiển thị số lượng lệnh Quick Access (ví dụ `⚡ 5 Quick Access`) bên cạnh tổng số lệnh và phân loại thực thi.

---

### Màn hình 3: SCR-03 — Quản lý Nhóm Lệnh & Điều phối Thứ tự Chạy (Command Groups & Sequencer)

#### 1. Mục đích & Vai trò
Thiết lập danh mục các nhóm lệnh (`command_group`), gắn cờ tự khởi động cùng app (`autostart`), và sắp xếp thứ tự thực thi tuần tự (`execution_order`) giữa các lệnh trong nhóm.

#### 2. Wireframe Chi tiết

```
+----------------------------------------------------------------------------------------------------+
| [=] Command Groups       [🔍 Search groups...]                             [+ Tạo Nhóm Mới]        |
+----------------------------------------------------------------------------------------------------+
| [CARD 1: Web Platform Development]                                             [Autostart: [ON ] ] |
| Mô tả: Khởi động toàn bộ stack phát triển cục bộ cho web app                   Trạng thái: 2/3 run |
| Lệnh thực thi tuần tự theo execution_order:                                                        |
|   1. ⠿ [Argv] docker-postgres-start    (Timeout: 10s)                          [Active: Code 0]    |
|   2. ⠿ [Shell] nestjs-backend-api      (Wait: until ready)                     [Running: PID 2845] |
|   3. ⠿ [Shell] vite-frontend-dev       (Wait: parallel)                        [Running: PID 2841] |
| Hành động: [▷ Chạy toàn nhóm]  [⏹ Dừng toàn nhóm]  [✎ Sắp xếp & Chỉnh sửa]  [🗑 Xóa nhóm]          |
|----------------------------------------------------------------------------------------------------|
| [CARD 2: Cloudflare Remote Tunnel]                                             [Autostart: [OFF] ] |
| Mô tả: Mở đường hầm bảo mật cho staging preview                                Trạng thái: Idle    |
| Lệnh thực thi:                                                                                     |
|   1. ⠿ [Argv] cloudflared tunnel run dev-tunnel                                [Idle]              |
| Hành động: [▷ Chạy toàn nhóm]  [⏹ Dừng toàn nhóm]  [✎ Sắp xếp & Chỉnh sửa]  [🗑 Xóa nhóm]          |
|----------------------------------------------------------------------------------------------------|
| [CARD 3: Database Migration & Seed]                                            [Autostart: [OFF] ] |
| Mô tả: Chạy migrate DB rồi tự thoát                                            Trạng thái: Idle    |
| Lệnh thực thi:                                                                                     |
|   1. ⠿ [Shell] pnpm prisma migrate dev                                         [Idle]              |
|   2. ⠿ [Shell] pnpm prisma db seed                                             [Idle]              |
| Hành động: [▷ Chạy toàn nhóm]  [⏹ Dừng toàn nhóm]  [✎ Sắp xếp & Chỉnh sửa]  [🗑 Xóa nhóm]          |
+----------------------------------------------------------------------------------------------------+
```

#### 3. Các Tính năng Đặc thù
* **Autostart Switch:** Toggle trực tiếp cờ `autostart` trên card. Khi bật ON, hệ thống kích hoạt nhóm này tự động ngay khi ứng dụng khởi chạy và đã nắm giữ Single-Instance Lock.
* **Kéo thả Sắp xếp Thứ tự (`execution_order`):** Icon tay cầm kéo thả `⠿` cho phép hoán đổi vị trí nhanh các lệnh, tự động cập nhật lại trường `execution_order` (1, 2, 3...) trong SQLite `group_membership`.
* **Play All Sequence:** Khi nhấn "Chạy toàn nhóm", Process Manager Rust sẽ duyệt theo thứ tự `execution_order`.

---

### Màn hình 4: SCR-04 — Lịch sử Phiên Chạy & Nhật ký Sự kiện (Session History & Logs)

#### 1. Mục đích & Vai trò
Theo dõi các phiên chạy trong quá khứ được lưu tĩnh trong SQLite (`run_session` và `run_event`). Cung cấp thông tin chẩn đoán lỗi (exit code, thời lượng chạy, PID lúc chạy) mà không làm phình cơ sở dữ liệu do không ghi stream log PTY vào đĩa.

#### 2. Wireframe Chi tiết

```
+----------------------------------------------------------------------------------------------------+
| [=] Session History & Event Logs     [Filter: All Groups / Web Platform]  [Date: Today / Last 7d]  |
+----------------------------------------------------------------------------------------------------+
| DANH SÁCH PHIÊN (run_session)       | CHI TIẾT SỰ KIỆN THỰC THI (run_event của session #108)        |
|-------------------------------------+--------------------------------------------------------------|
| [SESSION #108] Web Platform Dev     | Nhóm: Web Platform Dev | Bắt đầu: 2026-09-25 14:20:05        |
| Started: 14:20:05 | Status: RUNNING | Trạng thái tổng: Đang chạy (Active)                          |
| 3 commands | 2 active, 1 ended      |--------------------------------------------------------------|
|                                     | COMMAND          | STARTED  | ENDED    | EXIT | PID  | LOG MEMORY|
| [SESSION #107] DB Migration & Seed  |------------------+----------+----------+------+------+-----------|
| Started: 11:05:12 | Status: SUCCESS | docker-postgres  | 14:20:05 | 14:20:10 | 0    | 2830 | [Xem Log] |
| Duration: 45s | Exit Code: 0        | nestjs-backend   | 14:20:10 | -        | -    | 2845 | [Xem PTY] |
|                                     | vite-frontend    | 14:20:12 | -        | -    | 2841 | [Xem PTY] |
| [SESSION #106] Cloudflare Tunnel    |--------------------------------------------------------------|
| Started: 09:15:00 | Status: FAILED  | Chẩn đoán nhanh:                                             |
| Exit code 1 (Tunnel credentials err)| Lệnh 'docker-postgres' kết thúc thành công (exit 0) sau 5s.  |
|                                     | Tiến trình backend & frontend đang stream PTY in-memory.     |
+-------------------------------------+--------------------------------------------------------------+
```

#### 3. Quy định Hiển thị & Lưu trữ Dữ liệu
* **Tách biệt Triệt để DB vs In-Memory:**
  * DB SQLite chỉ lưu: Thời gian bắt đầu (`started_at`), Thời gian kết thúc (`ended_at`), Trạng thái (`status`), Mã thoát (`exit_code`), và Mã tiến trình (`pid` phục vụ chẩn đoán tạm thời).
  * Cột **LOG MEMORY:**
    * Nếu phiên đang chạy hoặc vừa chạy trong phiên app hiện tại: Cho phép nhấn `[Xem PTY]` để xem nội dung từ Ring Buffer in-memory.
    * Nếu app đã từng khởi động lại hoặc session cũ: Nút chuyển sang trạng thái xám `[Đã giải phóng]` kèm tooltip: *"Tuân thủ kiến trúc bảo mật & hiệu năng: Log luồng PTY không lưu trữ ra đĩa cứng"*.

---

### Màn hình 5: SCR-05 — Cài đặt Hệ thống, Sao lưu & Khôi phục (Settings, Backup & Restore)

#### 1. Mục đích & Vai trò
Quản lý cấu hình cấp ứng dụng, cơ chế tự khởi động cùng OS, quản lý bộ nhớ đệm PTY, và thực hiện quy trình sao lưu / phục hồi SQLite an toàn với cơ chế kiểm tra tính toàn vẹn (Integrity Check) và Rollback tự động.

#### 2. Wireframe Chi tiết

```
+----------------------------------------------------------------------------------------------------+
| [=] Settings & Data Management                                                                     |
+----------------------------------------------------------------------------------------------------+
| [TAB 1: Tự Khởi Động & Hệ Thống]  [TAB 2: Terminal & Buffer]  [TAB 3: Sao Lưu & Khôi Phục Dữ Liệu] |
+----------------------------------------------------------------------------------------------------+
| 📦 SAO LƯU DỮ LIỆU CỤC BỘ (BACKUP / EXPORT)                                                        |
| Tạo bản sao snapshot toàn vẹn của cơ sở dữ liệu SQLite (WAL mode) bằng lệnh VACUUM INTO an toàn.    |
| Bản sao lưu bao gồm: Danh mục lệnh, Nhóm lệnh, Cấu hình thứ tự và Lịch sử phiên chạy.               |
|                                                                                                    |
| Vị trí lưu mặc định: ~/backups/command-manager/                                                    |
| Tên file tự sinh:    cm_backup_2026-09-25_160821.sqlite                                            |
|                                                                                                    |
| [ 📥 Xuất Bản Sao Lưu Ngay (Export Backup) ]  -- Kiểm tra PRAGMA integrity_check trước khi báo OK  |
|----------------------------------------------------------------------------------------------------|
| ⚠️ KHÔI PHỤC DỮ LIỆU (RESTORE / IMPORT)                                                             |
| Nạp dữ liệu từ file backup .sqlite bên ngoài vào ứng dụng.                                         |
| Quy trình an toàn 7 bước:                                                                          |
|   1. Kiểm tra tính toàn vẹn (integrity_check) & Schema version                                     |
|   2. Tự động sao lưu dự phòng file app.db hiện tại                                                 |
|   3. Dừng an toàn mọi tiến trình & phiên chạy đang active                                          |
|   4. Đóng toàn bộ connection SQLite, xóa sạch app.db-wal & app.db-shm                             |
|   5. Ghi đè file mới & Khởi tạo lại kết nối                                                        |
|   6. Tự động Rollback hoàn trả nếu việc mở DB mới gặp lỗi                                          |
|                                                                                                    |
| [ 📤 Chọn Tệp Sao Lưu Để Khôi Phục... ]                                                            |
|----------------------------------------------------------------------------------------------------|
| ⚙️ THIẾT LẬP VÒNG ĐỜI TIẾN TRÌNH & BỘ NHỚ                                                          |
| Kích thước Ring Buffer in-memory mỗi PTY:  [ 2 MB       ▼ ] (Giới hạn byte để chống tràn RAM)      |
| Thời gian chờ dừng tiến trình (Graceful):  [ 8 giây     ▼ ] (SIGTERM -> chờ timeout -> SIGKILL)    |
| Tự khởi động cùng Hệ điều hành (OS Boot):  [ BẬT (ON)   ▼ ] (tauri-plugin-autostart)               |
+----------------------------------------------------------------------------------------------------+
```

#### 3. Tab 4: Phím Tắt (Keyboard Shortcuts Editor)

##### 3.1. Mục đích & Phạm vi
Cho phép người dùng xem, tìm, đổi, thêm, gỡ và khôi phục phím tắt của mọi tác vụ trong ứng dụng, theo mô hình của VS Code (`Ctrl+K Ctrl+S`). Tab này thay cho bảng tĩnh ở mục 7.2: bảng đó chỉ còn là **danh sách mặc định**.

Hiện phím tắt nằm rải rác ở `AppShell.vue`, `DockHost.vue`, `GroupTree.vue` và `XtermPane.vue`, và nhãn gợi ý (`title="... (Ctrl+N)"`) được viết cứng. Để tính năng này hoạt động, mọi phím tắt phải đi qua **một registry và một bộ điều phối duy nhất** (mục 3.7).

**Ngoài phạm vi v1:**
* Chord hai bước kiểu `Ctrl+K Ctrl+S`. Định dạng dữ liệu vẫn để chỗ cho chord (mục 3.5).
* Biểu thức `when` tự do. Chỉ dùng danh sách phạm vi cố định ở mục 3.4.
* Phím tắt toàn hệ điều hành khi app không có focus.

* **Stitch Screen Reference:** Screen ID `1e3f3759e99e4a67a1fb95b6304db408` tại Project `14914224436748087443`.

##### 3.2. Wireframe Tab Phím Tắt

```
+----------------------------------------------------------------------------------------------------+
| [=] Settings & Data Management                                                                     |
+----------------------------------------------------------------------------------------------------+
| [Sao Lưu & Phục Hồi]  [Hệ Thống & Khởi Động]  [Terminal & Hiệu Năng]  [⌨ Phím Tắt]                |
+----------------------------------------------------------------------------------------------------+
| [🔍 Tìm theo tên tác vụ, ID hoặc phím...                                     ] [⌨ Ghi phím] [⋯]   |
| Lọc: (● Tất cả 28) ( Đã tùy chỉnh 3 ) ( ⚠ Xung đột 1 )      Phạm vi: [ Tất cả phạm vi      ▼ ]   |
|----------------------------------------------------------------------------------------------------|
| TÁC VỤ                              | PHÍM TẮT              | PHẠM VI            | NGUỒN              |
|----------------------------------------------------------------------------------------------------|
| ▾ ỨNG DỤNG & ĐIỀU HƯỚNG                                                                            |
|   Mở Command Palette                | [Ctrl] + [K]          | Toàn ứng dụng      | Mặc định           |
|   Thoát ứng dụng                    | [Ctrl] + [Q]          | Toàn ứng dụng      | Mặc định           |
|   Đi đến Cài đặt                    | [Ctrl] + [5]          | Toàn ứng dụng      | Mặc định           |
|                                     | [Ctrl]+[Shift]+[S]    | Toàn ứng dụng      | Mặc định           |
| ▾ WORKSPACE TERMINAL                                                                               |
| ● Mở terminal mới (cùng cwd)        | [Ctrl] + [T]          | Workspace          | Người dùng   ✎ ↺ ✕ |  <- hàng đã sửa: chấm xanh bên trái
| ⚠ Chia đôi panel sang phải          | [Ctrl]+[Alt]+[R]      | Workspace          | Mặc định           |  <- xung đột: icon vàng, hover xem chi tiết
|   Phóng to / khôi phục panel        | [Ctrl]+[Shift]+[Z]    | Workspace          | Mặc định           |
|   Đóng panel đang chọn              | —                     | Workspace          | Đã gỡ        ↺     |  <- binding mặc định bị gỡ: chữ mờ, gạch ngang
| ▾ TERMINAL                                                                                         |
|   Bật / tắt gợi ý lệnh              | [Ctrl] + [Space]      | Terminal đang gõ   | Mặc định           |
|   Nhận toàn bộ gợi ý mờ             | [End]  ·  [→]         | Terminal có gợi ý  | Cố định 🔒          |  <- phím cố định: chỉ xem
|----------------------------------------------------------------------------------------------------|
| ⓘ Phím tắt áp dụng ngay khi thay đổi, không cần bấm "Lưu Cài Đặt".                                 |
+----------------------------------------------------------------------------------------------------+

Menu [⋯]:  Xuất ra JSON...  |  Nhập từ JSON...  |  Khôi phục toàn bộ về mặc định
```

* **Ô tìm kiếm:** Lọc theo tên tác vụ, ID (`workspace.splitRight`) hoặc chuỗi phím (`ctrl+alt`). Kết quả khớp cập nhật ngay khi gõ, có debounce 100ms.
* **Nút `⌨ Ghi phím`:** Bật chế độ ghi. Khi bật, ô tìm kiếm không nhận ký tự mà ghi lại tổ hợp phím vừa nhấn, rồi lọc các tác vụ đang dùng đúng tổ hợp đó. Dùng để trả lời câu hỏi "phím này đang làm gì?". Bấm lại hoặc nhấn `Esc` để tắt.
* **Bộ lọc:** *Tất cả* · *Đã tùy chỉnh* (gồm hàng nguồn Người dùng và Đã gỡ) · *Xung đột*. Dropdown Phạm vi lọc theo mục 3.4.
* **Nhóm:** Tác vụ được nhóm theo danh mục của registry. Mỗi nhóm thu gọn được.
* **Một tác vụ có nhiều phím:** Hiển thị mỗi phím một dòng con, tên tác vụ chỉ ghi ở dòng đầu (ví dụ "Đi đến Cài đặt").
* **Thao tác trên hàng** (hiện khi hover hoặc focus):
  * `✎` hoặc nháy đúp: mở MOD-16 để đổi phím.
  * `+` (trong menu chuột phải): thêm một phím nữa cho tác vụ.
  * `↺`: khôi phục hàng đó về mặc định.
  * `✕`: gỡ phím. Tác vụ vẫn chạy được từ Command Palette.
* **Hàng có phạm vi Cố định 🔒:** Chỉ hiển thị để người dùng biết, không có thao tác. Đây là các phím của popup gợi ý (`↑ ↓ Enter Esc`) và `Esc` đóng modal.
* **Bàn phím:** `↑ ↓` di chuyển giữa các hàng, `Enter` mở MOD-16, `Delete` gỡ phím, `Ctrl+F` focus ô tìm kiếm.

##### 3.3. Dữ liệu Hiển thị (Data Binding)

| Cột | Nguồn | Ghi chú |
| :--- | :--- | :--- |
| Tác vụ | `KeyCommand.title` | Tooltip hiển thị `KeyCommand.id` để người dùng copy vào JSON. |
| Phím tắt | Binding hiệu lực | Render từng phím thành `<kbd>`. Hiển thị `Cmd` thay cho `Ctrl` trên macOS khi binding dùng `mod`. |
| Phạm vi | `binding.when` | Nhãn tiếng Việt lấy theo bảng 3.4. |
| Nguồn | So với mặc định | *Mặc định* / *Người dùng* / *Đã gỡ* / *Cố định*. |

##### 3.4. Phạm vi Áp dụng (`when`)

Danh sách phạm vi cố định. Phạm vi hẹp hơn được ưu tiên khi trùng phím.

| ID | Nhãn | Hoạt động khi | Độ ưu tiên |
| :--- | :--- | :--- | :--- |
| `global` | Toàn ứng dụng | Luôn luôn, trừ khi đang có modal | 1 |
| `workspace` | Workspace | Route hiện tại là `/workspace` | 2 |
| `explorer` | Cây nhóm lệnh | Focus nằm trong `GroupTree` | 3 |
| `terminal` | Terminal đang gõ | Focus nằm trong một `XtermPane` | 3 |
| `files` | Trình quản lý file | Focus nằm trong một Files pane (SCR-08), không tính ô đổi tên / ô đường dẫn đang sửa | 3 |
| `suggest` | Terminal có gợi ý | Focus ở terminal **và** đang có popup hoặc ghost text | 4 (Cố định) |
| `modal` | Modal | Đang có modal hoặc dialog mở | 5 (Cố định) |

* Khi đang có modal, mọi binding ngoài phạm vi `modal` đều bị bỏ qua, tức là không thể tạo terminal mới khi dialog đang mở.
* Phạm vi `terminal` và `files` cũng thỏa `workspace`, vì cả hai chỉ nằm trong workspace. Vì vậy `Ctrl+N` khai báo ở `workspace` vẫn chạy khi đang gõ trong terminal, giống hành vi hiện tại.

##### 3.5. Lưu trữ & Định dạng

* **Không cần migration.** Ghi vào bảng `app_setting` có sẵn với key `keybindings`. Giá trị là JSON và **chỉ lưu phần khác mặc định**, như `keybindings.json` của VS Code. Nhờ vậy, khi phiên bản sau đổi phím mặc định, người dùng chưa tùy chỉnh phím đó sẽ tự nhận phím mới.
* **Định dạng** (cũng là định dạng Xuất/Nhập JSON):
  ```json
  [
    { "key": "ctrl+t",       "command": "workspace.newTerminal", "when": "workspace" },
    { "key": "ctrl+n",       "command": "-workspace.newTerminal" },
    { "key": "ctrl+shift+w", "command": "-workspace.closePanel" }
  ]
  ```
  * `command` có tiền tố `-` nghĩa là gỡ binding mặc định trùng `key` (và trùng `when` nếu có ghi).
  * `key` là chuỗi chữ thường, các modifier theo thứ tự cố định `mod+ctrl+shift+alt+meta+<phím>`. Alias `mod` nghĩa là `ctrl` trên Linux/Windows và `meta` trên macOS, nên không được dùng chung với `ctrl` hoặc `meta`. Mục thêm phím bắt buộc có `when` (`global`/`workspace`/`explorer`/`terminal`/`files`/`suggest`); mục gỡ (`-id`) có thể bỏ `when`. Chord sau này sẽ ghi dạng `"ctrl+k ctrl+s"`, cách nhau bằng dấu cách.
* **Nhập JSON:**
  * Kiểm tra schema. Bỏ qua mục có `command` không tồn tại và báo số mục bị bỏ qua.
  * Không ghi đè ngay: hiện bảng xem trước "thêm X / gỡ Y / xung đột Z", người dùng xác nhận rồi mới lưu.
* **Lưu:** Mỗi thao tác sửa, gỡ hay khôi phục được lưu ngay qua `keybindings_set` (không đi qua nút "Lưu Cài Đặt" ở header). Khi đang ở tab này, nút header ẩn đi để tránh hiểu lầm. Lưu lỗi thì hoàn tác thay đổi trên UI và hiện toast lỗi.

* **IPC backend (`src-tauri/src/keybindings.rs`):**

  | Lệnh | Vai trò |
  | :--- | :--- |
  | `keybindings_get()` | Trả danh sách override đã chuẩn hóa. Giá trị lưu bị hỏng (backup cũ, sửa DB tay) thì chỉ trả các mục còn hợp lệ, không báo lỗi. |
  | `keybindings_set(entries)` | Ghi đè toàn bộ danh sách. Kiểm tra chặt: một mục sai thì từ chối cả lần lưu và báo `Mục #n: ...`. Trả về danh sách đã chuẩn hóa. |
  | `keybindings_reset(confirmed)` | Xóa toàn bộ tùy chỉnh. |
  | `keybindings_parse(json)` | Kiểm tra file nhập mà không lưu. Trả `{ entries, skipped: [{ index, reason }] }` để UI dựng bảng xem trước. |
  | `keybindings_export(dest?)` | Ghi file JSON và trả đường dẫn. Mặc định ghi vào thư mục dữ liệu app, giống `backup_export`. |

  * `settings_set` từ chối key `keybindings`, để mọi lần ghi phải qua bước kiểm tra.
  * Backend kiểm tra cú pháp (phím, modifier, phạm vi, định dạng ID) và các quy tắc ở mục 3.6. ID có tồn tại hay không là việc của registry ở frontend.
  * Tối đa 500 mục. Mục trùng hoàn toàn chỉ giữ lần xuất hiện cuối.

##### 3.6. Quy tắc Nhận & Chuẩn hóa Phím

1. **Không bao giờ bắt phím khi đang gõ IME** (ibus-unikey, xem các lỗi IME đã gặp):
   * Bỏ qua nếu `event.isComposing`, `event.key === 'Process'` hoặc `keyCode === 229`.
   * Không đổi giá trị textarea của xterm.
2. **Dùng `event.code`, không dùng `event.key`, để xác định phím chính:**
   * Không phụ thuộc layout bàn phím và Shift. Ví dụ code hiện tại phải viết `e.key === '0' || e.key === ')'`.
   * `KeyN` → `n`, `Digit0` → `0`, `Backslash` → `\`, `Space` → `space`.
   * Nhãn hiển thị cũng sinh từ `code`.
3. **Ràng buộc khi gán phím:**
   * Mọi binding (ở mọi phạm vi gán được) phải có ít nhất một trong `Ctrl/Alt/Meta`, trừ `F1`–`F24`. Shift đơn lẻ không đủ, để không cướp ký tự khi gõ trong terminal hay ô lọc.
   * Không cho gán phím chỉ gồm modifier.
   * Phím bị khóa, không gán được vì app không nhận được hoặc gán sẽ làm hỏng UI: `Tab`, `Shift+Tab`, `Esc` đơn, `Ctrl+Alt+Del`, `Ctrl+Alt+F1..F12` (đổi TTY trên Linux).
4. **Cảnh báo phím dành cho shell** (vẫn cho gán nhưng hiện cảnh báo vàng trong MOD-16):
   * Phạm vi bao trùm terminal (`global`, `workspace`, `terminal`) và phím là `Ctrl+C/D/Z/L/R/A/E/U/W/K` hoặc `Ctrl+Left/Right`.
   * Nội dung: "Shell và các chương trình như vim, htop đang dùng phím này (ví dụ `^C` = dừng lệnh). Gán sẽ khiến terminal không nhận được phím đó nữa."
5. **Xung đột:**
   * Hai binding hiệu lực cùng `key` và phạm vi chồng nhau (cùng phạm vi, hoặc một bên là `global`) thì cả hai hàng hiện icon ⚠.
   * Khi chạy: phạm vi ưu tiên cao hơn thắng. Nếu cùng phạm vi thì binding Người dùng thắng Mặc định, và binding Người dùng sau thắng binding trước.

##### 3.7. Kiến trúc Triển khai (Ràng buộc Kỹ thuật)

* **Registry `src/keybindings/registry.ts`:**
  * Khai báo `KeyCommand { id, title, category, defaults: { key, when }[], locked?: boolean }`.
  * Đây là nguồn sự thật duy nhất. Bảng 7.2 sinh ra từ đây, hoặc ít nhất phải khớp với đây.
* **Đăng ký handler:** Mỗi component đăng ký handler cho tác vụ của mình khi mount và hủy khi unmount, qua `useKeyCommand('workspace.splitRight', handler)`. Tác vụ không có handler đang sống (ví dụ đang không ở workspace) thì không khớp, phím được trả về luồng bình thường.
* **Một listener duy nhất:**
  * Gắn `window.addEventListener('keydown', ..., { capture: true })`.
  * Thay cho các `handleGlobalKeydown` trong `AppShell.vue` và `DockHost.vue`, và phần `Ctrl+F` trong `GroupTree.vue`.
* **Terminal:** `attachCustomKeyEventHandler` của `XtermPane` hỏi dispatcher "phím này có khớp binding nào không".
  * Có khớp: `return false` để xterm không gửi phím vào PTY. Thay cho đoạn chặn `Ctrl+N` viết cứng hiện tại.
  * Đồng thời sửa lỗi hiện có: `Ctrl+Alt+R` vừa chia panel vừa gửi `ESC ^R` vào shell.
* **Nhãn gợi ý động:**
  * Thay mọi chuỗi cứng `(Ctrl+Alt+R)` trong `title=` và `<kbd>` bằng `keyLabel('workspace.splitRight')`.
  * Áp dụng cho TilingPanel, DockHost, SessionsDrawer, CommandPalette, Titlebar và GroupTree.
  * Tác vụ không có phím thì không hiện phần ngoặc.
* **Command Palette:** Liệt kê mọi `KeyCommand` có handler đang sống, hiển thị phím bên phải. Nhờ vậy, tác vụ bị gỡ phím vẫn chạy được.
* **Tạm dừng dispatcher khi đang ghi phím** (MOD-16 và nút `⌨ Ghi phím`), để `Ctrl+N` không mở terminal trong lúc người dùng đang gán phím.

##### 3.8. Danh sách Tác vụ Khởi đầu (Lấy từ Code Hiện Tại)

| ID | Tác vụ | Mặc định | Phạm vi |
| :--- | :--- | :--- | :--- |
| `app.commandPalette` | Mở / đóng Command Palette | `Ctrl+K` | global |
| `app.quit` | Thoát ứng dụng (Graceful Shutdown) | `Ctrl+Q` | global |
| `app.toggleDevtools` | Mở / đóng Inspect. Chỉ có trong bản dev: không xuất hiện trong registry của bản build, và lệnh `app_toggle_devtools` báo lỗi ở bản release | `Ctrl+Shift+I` | global |
| `nav.workspace` | Đi đến Workspace | `Ctrl+1` | global |
| `nav.commands` | Đi đến Thư viện lệnh | `Ctrl+2` | global |
| `nav.groups` | Đi đến Nhóm lệnh | `Ctrl+3` | global |
| `nav.history` | Đi đến Lịch sử | `Ctrl+4` | global |
| `nav.settings` | Đi đến Cài đặt | `Ctrl+5`, `Ctrl+Shift+S` | global |
| `nav.templates` | Đi đến Mẫu lệnh | `Ctrl+6` | global |
| `nav.keybindings` | Mở trang Phím tắt | `Ctrl+Shift+K` | global |
| `nav.servers` | Đi đến Máy chủ SSH (SCR-07) — *mới* | `Ctrl+7` | global |
| `ssh.connect` | Mở Command Palette lọc sẵn danh sách host SSH — *mới* | `Ctrl+Shift+H` | global |
| `transfers.toggle` | Mở / đóng ngăn Transfers — *mới* | `Ctrl+Shift+J` | global |
| `files.open` | Mở Files pane theo ngữ cảnh: terminal SSH → host đó tại cwd; terminal local → local tại cwd; còn lại → home local — *mới* | `Ctrl+Shift+E` | workspace |
| `explorer.focusFilter` | Focus ô lọc nhóm & lệnh | `Ctrl+F` | explorer |
| `workspace.newTerminal` | Mở terminal mới (cùng cwd) | `Ctrl+N` | workspace |
| `workspace.newWindow` | Mở Cửa Sổ workspace mới | `Ctrl+Shift+T` | workspace |
| `workspace.splitRight` | Chia đôi panel sang phải | `Ctrl+Alt+R` | workspace |
| `workspace.splitDown` | Chia đôi panel xuống dưới | `Ctrl+Alt+D` | workspace |
| `workspace.balanceSplits` | Cân bằng tỉ lệ chia 50:50 | `Ctrl+Alt+0` | workspace |
| `workspace.toggleZoom` | Phóng to / khôi phục panel | `Ctrl+Shift+Z` | workspace |
| `workspace.toggleSync` | Bật / tắt phát phím đồng bộ | `Ctrl+Alt+S` | workspace |
| `workspace.closePanel` | Đóng panel đang chọn | `Ctrl+Shift+W` | workspace |
| `terminal.toggleSuggest` | Bật / tắt popup gợi ý | `Ctrl+Space` | terminal |
| `terminal.copy` | Sao chép vùng chọn (không có vùng chọn thì không làm gì, phím không lọt vào shell) | `Ctrl+Shift+C` | terminal |
| `terminal.paste` | Dán clipboard vào terminal (đọc qua `clipboard_read_text` ở Rust, có bracketed paste) | `Ctrl+Shift+V` | terminal |
| `terminal.find` | Mở thanh tìm kiếm của terminal (`@xterm/addon-search`): Enter / Shift+Enter đi tới kết quả sau / trước, Esc đóng, có phân biệt hoa thường và regex | `Ctrl+Shift+F` | terminal |
| `terminal.kill` | Mở MOD-01 để chọn Dừng mềm (SIGTERM) hoặc Cưỡng bức (SIGKILL) cho terminal đang focus | `Ctrl+Shift+X` | terminal |
| `files.rename` | Đổi tên mục đang chọn — *mới* | `F2` | files |
| `files.refresh` | Làm mới danh sách — *mới* | `F5` | files |
| `files.newFolder` | Tạo thư mục — *mới* | `Ctrl+Shift+N` | files |
| `files.toggleHidden` | Hiện / ẩn file ẩn — *mới* | `Ctrl+H` | files |
| `files.selectAll` | Chọn tất cả — *mới* | `Ctrl+A` | files |
| `files.copy` / `files.paste` | Sao chép mục đang chọn / dán vào thư mục đang mở (bộ nhớ tạm nội bộ, tạo job truyền) — *mới* | `Ctrl+C` / `Ctrl+V` | files |
| `files.open` / `files.up` / `files.delete` | Mở mục / lên thư mục cha / xóa (qua MOD-13) — *mới* | `Enter` / `Backspace` / `Delete` | files (🔒) |
| `terminal.acceptSuggestWord` | Nhận một từ của gợi ý mờ | `Ctrl+→` | suggest |
| `terminal.acceptSuggest` | Nhận toàn bộ gợi ý mờ | `End`, `→` | suggest (🔒) |
| `suggest.navigate` / `suggest.accept` / `suggest.close` | Di chuyển, chọn, đóng popup gợi ý | `↑ ↓` / `Enter` / `Esc` | suggest (🔒) |

* `nav.keybindings` là phím mới, mở thẳng `/settings?tab=keybindings`.
* Các dòng *mới* thuộc SCR-07/SCR-08, chỉ thêm vào registry khi có handler. `Enter`/`Backspace`/`Delete` trong Files pane là phím cố định (🔒) vì không có modifier (mục 3.6). Backend phải thêm `files` vào `SCOPES` trong `src-tauri/src/keybindings.rs`.
* Menu chuột phải mặc định của webview bị chặn trên toàn ứng dụng, ở cả bản dev. Sao chép, dán và Inspect dùng các phím tắt ở trên.
* Bảng 7.2 hiện ghi một số phím không có trong code: `Ctrl+\`, `Ctrl+Alt+←/→`, `Ctrl+Alt+M`, `Ctrl+W`, `Ctrl+R`, `Ctrl+Shift+C/V`. Bảng này cần được viết lại theo registry khi triển khai. Phím nào chưa có handler thì không đưa vào registry.

##### 3.9. Trạng thái Giao diện (UI States)
* **Không có kết quả tìm:** "Không có tác vụ nào khớp `<từ khóa>`". Kèm nút *Xóa bộ lọc*.
* **Có xung đột:** Badge `⚠ n` trên chip lọc Xung đột. Tab "⌨ Phím Tắt" ở thanh tab Settings cũng có chấm vàng.
* **Đang ghi phím:** Ô tìm kiếm viền màu accent, placeholder "Nhấn tổ hợp phím... (Esc để dừng)".
* **Lưu thất bại:** Hàng quay về giá trị cũ, kèm toast lỗi theo `.settings-toast.error`.
* **Khôi phục toàn bộ:** Mở `ConfirmDialog` (MOD-13) với nội dung "Xóa n tùy chỉnh phím tắt và quay về mặc định?".

---

### Màn hình 6: SCR-06 — Quản lý Thư viện Mẫu Lệnh (Command Templates)

#### 1. Mục đích & Vai trò
Quản lý các mẫu lệnh tái sử dụng chứa các tham số linh hoạt theo dạng placeholder (ví dụ: `ffmpeg -i {{input}} -crf {{crf}} {{output}}`). Cho phép xem danh sách template, quản lý các định nghĩa tham số, lưu lại các bộ giá trị thường dùng (Presets), xem trước câu lệnh đã render và kích hoạt thực thi nhanh trong tab PTY Terminal mà không cần nhập lại lệnh thủ công hay tiếp xúc trực tiếp với chuỗi dòng lệnh phức tạp.

#### 2. Wireframe Chi tiết

```
+----------------------------------------------------------------------------------------------------+
| [=] Command Templates    [🔍 Tìm kiếm template theo tên, placeholder...]  [Filter: All / Shell / Argv]|
|                          [+ Tạo Template Mới]                                                      |
+----------------------------------------------------------------------------------------------------+
| TÊN TEMPLATE      | KIỂU | CẤU TRÚC MẪU (TEMPLATE STRING)          | THAM SỐ (PARAMS)| LẦN CHẠY CUỐI | HÀNH ĐỘNG   |
|-------------------+------+-----------------------------------------+-----------------+---------------+-------------|
| FFmpeg Video Conv | Shell| ffmpeg -i {{input}} -crf {{crf}} {{out}} | 3 (1 secret)    | 10 phút trước | [▷] [✎] [⧉] [🗑] |
| Curl API Request  | Argv | curl -X {{method}} {{url}} -H {{auth}}  | 3 (1 secret)    | Hôm qua       | [▷] [✎] [⧉] [🗑] |
| Docker Run        | Shell| docker run -d -p {{host_port}}:{{port}} | 3 params        | 3 ngày trước  | [▷] [✎] [⧉] [🗑] |
| Postgres DB Dump  | Argv | pg_dump -h {{host}} -U {{user}} {{db}}  | 3 (1 secret)    | Chưa chạy     | [▷] [✎] [⧉] [🗑] |
+----------------------------------------------------------------------------------------------------+
| Tổng cộng: 4 templates | 2 Shell templates | 2 Direct Argv templates            | Trang: [<] 1 [>]    |
+----------------------------------------------------------------------------------------------------+
```

#### 3. Các Thành phần Giao diện & Data Binding
* **Header & Telemetry Ribbon:**
  * Huy hiệu `v2.2 Templates Engine`.
  * Nút `+ Tạo Template Mới`: Mở modal `TemplateEditorModal` (MOD-11) với mẫu trống.
  * 4 Thẻ Quick Stats Telemetry Ribbon:
    * `TỔNG TEMPLATE`: Đếm tổng số bản ghi trong `command_template`.
    * `SHELL TEMPLATES`: Số lượng template dùng môi trường Shell wrapper.
    * `DIRECT ARGV TEMPLATES`: Số lượng template dùng phân tách mảng `argv` trực tiếp.
    * `ĐÃ LƯU PRESETS`: Tổng số bộ tham số preset sẵn có từ `template_preset`.
* **Thanh Tìm Kiếm & Lọc:**
  * Khung nhập từ khóa tìm kiếm theo tên template hoặc cú pháp placeholder.
  * Filter Dropdown: `Tất cả` / `Direct Argv` / `Shell Execution`.
* **Bảng Danh Mục Mẫu Lệnh (Templates Table):**
  * **Tên Template (`name`):** Tên gợi nhớ và mô tả vắn tắt.
  * **Kiểu thực thi (`is_shell`):** Badge `Direct Argv` (Xanh lá) hoặc `Shell` (Vàng).
  * **Cấu trúc Mẫu (`template_string`):** Chuỗi mẫu monospaced highlight các biến dạng `{{param_name}}`.
  * **Danh sách Tham số (`params`):** Badge hiển thị số lượng tham số khai báo kèm số lượng secret (ví dụ: `3 params (1 secret)`).
  * **Lần chạy gần nhất:** Thời gian tương đối tính từ `run_session` có `template_id` tương ứng.
  * **Hành động (Action Buttons):**
    * `[▷]` **Chạy Template:** Mở modal `TemplateRunModal` (MOD-10) để điền params, chọn preset và thực thi.
    * `[✎]` **Chỉnh sửa Template:** Mở modal `TemplateEditorModal` (MOD-11) để sửa mẫu lệnh và danh sách `template_param`.
    * `[⧉]` **Nhân bản (Duplicate):** Tạo bản sao template kèm toàn bộ khai báo tham số.
    * `[🗑]` **Xóa:** Xóa template (CASCADE xóa các param và preset liên quan sau khi người dùng xác nhận).

#### 4. Các Trạng thái Giao diện (UI States)
* **Empty State:** Chưa tạo template nào: Hiển thị hình minh họa mẫu lệnh, thông điệp *"Chưa có Template nào. Tạo mẫu lệnh đầu tiên để tự động hóa công việc lặp đi lặp lại với tham số động"*.
* **Validation Warning State:** Khi template string chứa placeholder chưa được khai báo loại param trong bảng: Hiển thị badge cảnh báo màu vàng `⚠️ 1 placeholder chưa khai báo` cạnh tên template.


---

### Màn hình 7: SCR-07 — Quản lý Máy chủ SSH (SSH Hosts)

#### 1. Mục đích & Vai trò
Lưu danh sách máy chủ SSH (host profile) để mở terminal từ xa và duyệt file trên server chỉ bằng một cú bấm. Route `/servers`, biểu tượng 🌐 trên Activity Bar, nằm sau 🧩 Templates. Terminal SSH chạy trong Workspace (SCR-01) như mọi terminal khác, nên hưởng sẵn tiling, đổi tên, tìm kiếm, copy/paste và reattach buffer.
* **Stitch Screen Reference:** Screen ID `aa57f380bdf34671ad2bc10f3036aede` tại Project `14914224436748087443`.

#### 2. Quyết định Kỹ thuật (chốt trước khi triển khai)

| Vấn đề | Lựa chọn | Lý do |
| :--- | :--- | :--- |
| Thư viện SSH | **`russh` + `russh-sftp`** (Rust thuần, chạy trên tokio sẵn có của Tauri) | Terminal và SFTP dùng **chung một kết nối** nên chỉ xác thực một lần; chạy giống nhau trên Linux/Windows/macOS; không phụ thuộc OpenSSH cài trên máy hay libssh2/OpenSSL. |
| Thoát hiểm cho cấu hình lạ | Cờ profile **"Dùng OpenSSH hệ thống"**: chạy `ssh <alias>` trong PTY local như một terminal thường | Bao được `ProxyCommand`, `Match`, thẻ bảo mật FIDO… mà parser riêng không đọc. Đổi lại profile này **không có Files pane** (ẩn nút 📁). |
| Mật khẩu & passphrase | Người dùng chọn qua checkbox **"Lưu mật khẩu"** và nơi lưu: **OS keyring** (crate `keyring`: Secret Service / Windows Credential Manager / macOS Keychain, khuyến nghị) hoặc **SQLite của app** (bảng `ssh_secret`, mã hóa AES-256-GCM). Không chọn lưu thì hỏi lại mỗi lần kết nối. | Keyring an toàn hơn nhưng không phải máy nào cũng có (vd. Linux không chạy Secret Service); SQLite luôn dùng được. Không bao giờ ghi mật khẩu vào log hay trả về frontend. |
| Host key | TOFU: đọc `~/.ssh/known_hosts` (chỉ đọc) + `known_hosts` riêng trong `app_data_dir` (đọc/ghi) | Khóa lạ → MOD-18 hỏi. Khóa **đã đổi** → chặn cứng, không có nút "kết nối tiếp". |
| Phạm vi đọc `~/.ssh/config` | Chỉ dùng khi **Nhập**: `Host`, `HostName`, `Port`, `User`, `IdentityFile`, `ProxyJump` (1 cấp) | Profile sau khi nhập là bản sao độc lập; sửa config sau đó không tự đồng bộ. |
| Thứ tự xác thực (chế độ `Tự động`) | agent → khóa trong profile → `~/.ssh/id_ed25519`, `id_ecdsa`, `id_rsa` → keyboard-interactive / mật khẩu | Giống OpenSSH. Agent: Unix socket `SSH_AUTH_SOCK`; Windows named pipe `\\.\pipe\openssh-ssh-agent` (cần kiểm chứng hỗ trợ của russh khi triển khai). |

**Mô hình kết nối:**
* Một `SshConnection` cho mỗi host, đếm tham chiếu theo số channel đang mở (mỗi terminal là 1 channel `session` + `pty-req`; Files pane dùng 1 channel `sftp` chung cho cả host).
* Hết channel → giữ kết nối thêm 60 giây rồi đóng, để mở lại tab không phải xác thực lại.
* Keepalive mỗi 30 giây; 3 lần không phản hồi → trạng thái `Mất kết nối`.
* Vòng đời trạng thái: `Đang kết nối → Kiểm tra host key → Xác thực → Sẵn sàng → Mất kết nối`.

**Ghép vào hạ tầng PTY hiện có:**
* Tách trait `TerminalIo { write, resize, clone_reader }`. `PtySession` (local) và `SshChannelIo` (remote) cùng triển khai trait này.
* Nhờ đó ring buffer, backpressure, `pty_reattach`, `pty_write`, `pty_resize` dùng lại nguyên vẹn. `run_event_id` của terminal SSH có tiền tố `ssh:<uuid>`.
* Không tiêm shell integration lên server. Nếu shell phía server tự phát OSC 7 hoặc OSC 633 `P;Cwd` thì app vẫn đọc để biết cwd; không có thì cwd = `null`.
* Không ghi lịch sử lệnh của terminal SSH và tắt gợi ý (đúng nguyên tắc plan.md: không thấy marker thì không đoán).

#### 3. Wireframe Chi tiết

```
+----------------------------------------------------------------------------------------------------+
| 🌐 Máy chủ SSH                    [🔍 Lọc tên / host / tag...]   [⇩ Nhập ~/.ssh/config] [+ Thêm]   |
+----------------------------------------------------------------------------------------------------+
| ▌ TÊN               | ĐỊA CHỈ                       | XÁC THỰC   | TAG          | LẦN CUỐI   |        |
|----------------------------------------------------------------------------------------------------|
| ▌ prod-api          | deploy@10.0.4.12:22           | 🔑 Khóa    | prod         | 2 giờ trước| [⌨][📁][⋯] |
| ▌ prod-db  ● 2 tab  | postgres@10.0.4.20:22  ⤳ bastion | 🔐 Agent | prod, db     | Đang mở    | [⌨][📁][⋯] |
| ▌ bastion           | emil@bastion.example.com:2222 | 🔐 Agent   | prod         | Hôm qua    | [⌨][📁][⋯] |
| ▌ raspberry         | pi@192.168.1.40:22            | •••• Mật khẩu | home     | 5 ngày     | [⌨][📁][⋯] |
| ▌ legacy-box  ⚙     | legacy (OpenSSH hệ thống)     | —          | old          | Chưa       | [⌨]    [⋯] |
+----------------------------------------------------------------------------------------------------+
| 5 máy chủ · 1 đang kết nối (2 terminal, 1 SFTP) · known_hosts: 14 khóa                              |
+----------------------------------------------------------------------------------------------------+
```

* `▌` đầu hàng là **màu nhận diện** của host. Màu này lặp lại ở viền trái tab và header pane, để không gõ nhầm vào máy prod.
* `● 2 tab`: số terminal SSH đang mở tới host. `⤳ bastion`: đi qua jump host. `⚙`: profile dùng OpenSSH hệ thống.
* `[⌨]` mở terminal SSH vào khung đang focus của Workspace (chuyển sang `/workspace`). `[📁]` mở Files pane của host ở thư mục mặc định.
* `[⋯]` (menu của app, không phải menu chuột phải của webview): Sửa · Nhân bản · Kiểm tra kết nối · Sao chép lệnh `ssh …` · Quên mật khẩu đã lưu · Xóa.

#### 4. Quy tắc Tương tác
1. **Mở nhanh khi không ở `/servers`:**
   * Command Palette (`Ctrl+K`) tìm được host theo tên/tag, có tiền tố hiển thị `🌐`. `Enter` mở terminal, `Ctrl+Enter` mở Files pane.
   * Phím `ssh.connect` (`Ctrl+Shift+H`) mở Palette đã lọc sẵn chỉ còn host.
   * Menu `+` trên tab strip của panel có thêm mục "Terminal SSH…" và "Trình quản lý file".
2. **Nháy đúp hàng** = `[⌨]`. `Enter` trên hàng đang chọn cũng vậy.
3. **Xóa host:**
   * Dùng MOD-13 (ConfirmDialog). Nội dung nêu số tab đang mở; xóa sẽ ngắt các tab đó.
   * Xóa luôn mật khẩu đã lưu (keyring hoặc `ssh_secret`), **giữ** khóa trong `known_hosts` (khóa thuộc về máy, không thuộc profile).
4. **Nhập `~/.ssh/config`:**
   * Hiện danh sách `Host` đọc được, kèm ô chọn. Alias có ký tự đại diện (`*`, `?`) bị bỏ qua.
   * Alias đã có trong danh sách bị đánh dấu "Đã có" và mặc định không chọn.
   * Chỉ thị không hỗ trợ (`ProxyCommand`, `Match`, `LocalForward`…) hiện cảnh báo vàng ở từng hàng, kèm gợi ý bật "Dùng OpenSSH hệ thống".
5. **Kiểm tra kết nối:** chạy đủ các bước (host key → xác thực → mở SFTP) và hiện kết quả từng bước ✓/✗ ngay dưới hàng. Không mở terminal.
6. **Sao lưu (SCR-05):**
   * Bảng `ssh_host` và `ssh_secret` đi theo bản sao lưu, nhưng `ssh_secret` chỉ là bản mã. Khóa giải mã `secret.key` **không** nằm trong bản sao lưu.
   * Khôi phục trên cùng máy: mật khẩu dùng được ngay. Khôi phục sang máy khác (hoặc đã mất `secret.key`): không giải mã được → coi như chưa lưu, MOD-19 hỏi lại kèm ghi chú "Mật khẩu đã lưu không đọc được trên máy này".
   * Mật khẩu trong keyring không đi theo bản sao lưu.

#### 5. Terminal SSH trong Workspace (bổ sung SCR-01)

```
| ▌[●] prod-api · deploy@10.0.4.12 · ~/app  [📁] [◫][⬒][🗖][✕] |   <- header pane: màu host + user@host + cwd (nếu server báo)
|--------------------------------------------------------------|
| deploy@prod-api:~/app$ systemctl status api                  |
| ● api.service - API                                          |
|                                                              |
| ┌──────────────────────────────────────────────────────────┐ |
| │ ⚠ Mất kết nối tới prod-api (14:22:08) · Thử lại sau 4s   │ |   <- banner phủ đáy terminal, không xóa output cũ
| │                      [Kết nối lại ngay]  [Đóng tab]      │ |
| └──────────────────────────────────────────────────────────┘ |
```

* **Tab:** biểu tượng 🌐 thay cho ⚡, viền trái mang màu host, tooltip `deploy@10.0.4.12:22 · ed25519 SHA256:…`.
* **Trong lúc kết nối:** terminal in dòng mờ `Đang kết nối deploy@10.0.4.12…`, `Xác thực bằng khóa ~/.ssh/id_ed25519…`. Hỏi mật khẩu/OTP thì dùng MOD-19, không gõ vào terminal.
* **Mất kết nối:**
  * Tự thử lại 3 lần (2s, 4s, 8s), sau đó dừng và chờ người dùng bấm.
  * Kết nối lại mở **shell mới**: chương trình chạy dở trên server không quay lại được.
  * Output cũ được giữ, chèn dòng ngăn cách `──── kết nối lại 14:23:10 ────`.
* **Dừng (`terminal.kill`, MOD-01)** đổi nhãn cho phù hợp:
  * **Đóng phiên:** gửi EOF rồi đóng channel; shell ở xa thoát bình thường.
  * **Ngắt ngay:** đóng channel lập tức.
  * Cả hai **không** ảnh hưởng các tab khác dùng chung kết nối.
* **Đóng tab ≠ đóng phiên:** giữ đúng nguyên tắc 1.1.3. Channel vẫn sống và buffer vẫn nhận dữ liệu; mở lại từ Palette/SCR-07 thì reattach.
* **Thoát app:** MOD-09 đóng mọi channel và kết nối SSH trong cùng `shutdown_timeout_secs`.
* **Nút `[📁]` trên header:** mở Files pane của cùng host tại cwd hiện tại. Không biết cwd thì mở thư mục mặc định của profile, không có nữa thì mở home.

#### 5b. Keychain (kiểu Termius)

Tab **Keychain** trong `/servers` (`/servers?tab=keychain`) giữ các thông tin đăng nhập dùng lại cho nhiều máy chủ:

* **Khóa:** dán khóa OpenSSH / PEM / PuTTY `.ppk`, chọn tệp, hoặc sinh khóa ed25519 mới.
  * Nội dung khóa (và passphrase nếu nhập) lưu trong Keyring hoặc SQLite mã hóa, bắt buộc phải lưu.
  * Khóa `.ppk` được chuyển sang OpenSSH khi nhập.
  * Danh sách hiện thuật toán, fingerprint và số máy chủ / identity đang dùng. Có nút chép public key, đổi tên, xóa.
  * Sinh khóa xong, modal hiện public key để chép vào `~/.ssh/authorized_keys`.
* **Identity:** tên đăng nhập + mật khẩu (tùy chọn lưu) + khóa (tùy chọn). Đổi mật khẩu ở identity là mọi máy chủ dùng nó cùng đổi.
* **Trong MOD-17:**
  * Chọn **Identity** thì ô tên đăng nhập và mật khẩu của host bị ẩn / khóa.
  * Mục khóa có ba nguồn: **Từ Keychain** | **Tệp khóa** | **Dán nội dung khóa**.
  * Nút `+` cạnh hai ô chọn mở modal tạo khóa / identity và tự chọn mục vừa tạo.
* **Thứ tự gộp khi kết nối:**
  * Tên đăng nhập và mật khẩu lấy từ identity nếu có, không thì từ host.
  * Khóa lấy theo thứ tự: khóa Keychain của host → khóa của identity → nội dung khóa dán trên host → `key_path` → `~/.ssh/id_*`.
  * Passphrase đi theo khóa Keychain; với các nguồn khác thì đi theo host.
  * Mật khẩu / passphrase nhập ở MOD-19 được lưu về đúng chủ sở hữu (host, identity hoặc khóa).
* **Thứ tự thử khi đăng nhập:** khóa đã chọn được thử trước SSH agent. Mỗi khóa bị từ chối đều tính vào `MaxAuthTries`, nên một agent nhiều khóa có thể làm server ngắt kết nối trước khi tới khóa đúng.
* Migration `013_ssh_keychain.sql` tạo `ssh_key`, `ssh_identity`, `ssh_keychain_secret` và thêm `ssh_host.identity_id`, `ssh_host.key_id` (`ON DELETE SET NULL`).

| Lệnh IPC | Đầu vào | Kết quả / Ghi chú |
| :--- | :--- | :--- |
| `ssh_keychain_list` | — | `{ keys: [SshKey + used_by_hosts, used_by_identities], identities: [SshIdentity + used_by_hosts] }` |
| `ssh_key_import` | `name`, `private_key`, `passphrase?`, `store: 'keyring' \| 'sqlite'` | Kiểm tra khóa (và passphrase nếu có) trước khi lưu |
| `ssh_key_generate` | `name`, `store` | Khóa ed25519 mới, trả kèm `public_key` |
| `ssh_key_rename` / `ssh_key_delete` | `id`, `name` / `id`, `confirmed` | Xóa khóa thì host / identity dùng nó mất liên kết |
| `ssh_identity_create` / `ssh_identity_update` | `identity: { name, username, key_id? }`, `password?: SecretChange`, `store` | `store = 'none'` không lưu mật khẩu |
| `ssh_identity_delete` | `id`, `confirmed` | — |

#### 6. Dữ liệu & IPC

**Migration `011_ssh_hosts.sql`:**

```sql
CREATE TABLE ssh_host (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  host TEXT NOT NULL,
  port INTEGER NOT NULL DEFAULT 22 CHECK (port BETWEEN 1 AND 65535),
  username TEXT NOT NULL,
  auth_method TEXT NOT NULL DEFAULT 'auto' CHECK (auth_method IN ('auto', 'agent', 'key', 'password')),
  key_path TEXT,
  jump_host_id TEXT REFERENCES ssh_host(id) ON DELETE SET NULL,
  use_system_ssh INTEGER NOT NULL DEFAULT 0 CHECK (use_system_ssh IN (0, 1)),
  agent_forwarding INTEGER NOT NULL DEFAULT 0 CHECK (agent_forwarding IN (0, 1)),
  default_dir TEXT,
  secret_store TEXT NOT NULL DEFAULT 'none' CHECK (secret_store IN ('none', 'keyring', 'sqlite')),
  color TEXT,
  tags TEXT NOT NULL DEFAULT '',          -- phân tách bằng dấu phẩy
  sort_order INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  last_connected_at TEXT
);
```

**Lưu mật khẩu trong SQLite** (cùng migration 011):

```sql
CREATE TABLE ssh_secret (
  host_id TEXT NOT NULL REFERENCES ssh_host(id) ON DELETE CASCADE,
  kind TEXT NOT NULL CHECK (kind IN ('password', 'passphrase')),
  nonce BLOB NOT NULL,                    -- 12 byte ngẫu nhiên, mới cho mỗi lần ghi
  ciphertext BLOB NOT NULL,               -- AES-256-GCM, AAD = host_id || kind
  updated_at TEXT NOT NULL,
  PRIMARY KEY (host_id, kind)
);
```

* Khóa mã hóa: 32 byte ngẫu nhiên trong `<app_data_dir>/secret.key`, tạo ở lần lưu đầu tiên, quyền `0600` (Windows: ACL chỉ user hiện tại). File này không nằm trong DB nên không theo bản sao lưu.
* Mức bảo vệ cần nói rõ: chống lộ khi **chỉ** file DB hoặc bản sao lưu bị lấy đi. Ai đọc được cả thư mục dữ liệu app của user trên máy này vẫn giải mã được. Đó là lý do keyring vẫn là lựa chọn khuyến nghị.
* AAD gắn `host_id` để không chép bản mã của host này sang host khác được.

**Lưu trong keyring:** service `command-manager`, account `ssh:<host_id>:password` hoặc `ssh:<host_id>:passphrase`.

Cột `ssh_host.secret_store TEXT NOT NULL DEFAULT 'none' CHECK (secret_store IN ('none', 'keyring', 'sqlite'))` ghi nơi đang lưu. Đổi nơi lưu thì chuyển mật khẩu sang nơi mới rồi xóa ở nơi cũ, trong cùng một lệnh.

| Lệnh IPC | Đầu vào | Kết quả / Ghi chú |
| :--- | :--- | :--- |
| `ssh_hosts_list` | — | `SshHost[]` kèm `open_channels` (số channel đang mở trên kết nối dùng chung) |
| `ssh_hosts_create` | `host: SshHostInput`, `secrets?: SecretsInput` | Trả `SshHost`. Lưu mật khẩu lỗi thì không tạo host. |
| `ssh_hosts_update` | `id`, `host`, `secrets?` | Trả `SshHost`. Bỏ `secrets` = không đụng tới mật khẩu đã lưu. |
| `ssh_hosts_delete` | `id`, `confirmed` | Dừng các terminal SSH của host, ngắt kết nối, xóa mật khẩu đã lưu (keyring và `ssh_secret`) |
| `ssh_secret_status` | — | `{ keyring_available }` để UI bật/tắt lựa chọn keyring |
| `ssh_config_scan` | — | `{ path, hosts: ConfigHost[] }`; mỗi host có `unsupported[]` để hiện cảnh báo |
| `ssh_test_connection` | `host: SshHostInput`, `host_id?`, `password?`, `passphrase?`, `private_key?` | Chạy với giá trị đang nhập (chưa lưu), xong thì ngắt. Trả `{ ok, failed_stage: 'network' \| 'host_key' \| 'auth' \| null, error }` |
| `ssh_terminal_open` | `host_id`, `cols?`, `rows?` | `TerminalInfo` (giống `terminal_open`, `pid = 0`, `shell_kind = 'ssh'`). Host "OpenSSH hệ thống" chạy `ssh` trong PTY local. |
| `ssh_terminal_reconnect` | `run_event_id` | Mở shell mới cho tab đang `disconnected`; output cũ giữ nguyên, có dòng ngăn cách |
| `ssh_disconnect` | `host_id` | Đóng kết nối ngay |
| `ssh_forget_secret` | `host_id` | Xóa mật khẩu/passphrase đã lưu |
| `ssh_forget_host_key` | `host_id` | Xóa khóa của host trong `known_hosts` của app, trả số dòng đã xóa |
| `ssh_hostkey_respond` | `request_id`, `trust`, `remember?` (mặc định `true`) | Trả lời MOD-18 |
| `ssh_auth_respond` | `request_id`, `answers[]`, `store?: 'none' \| 'keyring' \| 'sqlite'` | Trả lời MOD-19; `answers` rỗng = hủy |

`SecretsInput = { store, password?: { action: 'keep' } \| { action: 'set', value } \| { action: 'clear' }, passphrase?: (như password), private_key?: (như password) }`. Migration `012_ssh_private_key.sql` thêm `ssh_host.key_source` (`file` \| `content`) và cho phép `ssh_secret.kind = 'private_key'`. `store = 'none'` xóa mọi mật khẩu đã lưu của host.

Sự kiện:
* `ssh://status { host_id, state, error }`, `state` ∈ `connecting`, `verifying`, `authenticating`, `ready`, `lost`, `closed`.
* `ssh://hostkey-request { request_id, prompt: { host_id, label, algorithm, fingerprint, changed } }`. `changed` khác `null` nghĩa là kết nối đã bị chặn, không cần trả lời.
* `ssh://auth-request { request_id, prompt: { host_id, label, kind, name, instructions, prompts: [{ text, echo }], storable, store, error, attempt } }`.
* Hai sự kiện request chờ tối đa 5 phút, hết giờ coi như hủy.
* Terminal SSH dùng chung `process://status`; có thêm trạng thái `disconnected` khi mất kết nối (tab và output được giữ, gọi `ssh_terminal_reconnect` để mở lại).

---

### Màn hình 8: SCR-08 — Trình Quản lý File & Kéo Thả Truyền File (Files Pane + Transfers)

#### 1. Mục đích & Vai trò
Duyệt file trên máy local và trên các server SSH, rồi chuyển file giữa chúng bằng kéo thả. Files pane **không phải route riêng**: nó là một **loại tab mới** trong tiling của Workspace (SCR-01), nên đặt được cạnh terminal SSH, chia khung, kéo tab sang panel khác như terminal.

* `OpenTabItem` có thêm `kind: 'terminal' | 'files'`. Tab `files` mang `location: { kind: 'local' } | { kind: 'ssh', hostId }` và `path`.
* Layout gợi ý khi mở Files pane lần đầu cho một host: chia phải panel hiện tại thành **Local | Server**, kiểu WinSCP/FileZilla nhưng mỗi bên là một tab độc lập.
* **Stitch Screen Reference:** Screen ID `7813737d88334282b99d4ed4d24d7cd0` tại Project `14914224436748087443`.

#### 2. Wireframe Chi tiết

##### 2.1. Hai Files pane cạnh nhau, đang kéo 3 file từ local lên server

```
+-----------------------------------------------+------------------------------------------------+
| [📁 Local · ~/build] [x] [+]                  | ▌[📁 prod-api · /var/www/app] [x] [+]          |
|-----------------------------------------------+------------------------------------------------|
| [↑] [⟳] [＋📁]  ~ / build /            [👁 ẩn] | [↑] [⟳] [＋📁]  / var / www / app /    [👁 ẩn] |  <- breadcrumb, bấm để sửa đường dẫn
|-----------------------------------------------+------------------------------------------------|
| TÊN ▲               KÍCH THƯỚC   SỬA ĐỔI       | TÊN ▲           KÍCH THƯỚC  SỬA ĐỔI    QUYỀN   |
| 📁 assets                  —     14:02         | 📁 releases          —     Hôm qua   drwxr-x |
| ▓ 📄 app.js           1.2 MB     14:05 ▓       | ┏━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┓|
| ▓ 📄 app.js.map       3.4 MB     14:05 ▓       | ┃ 📁 public       —     3 ngày   drwxr-x     ┃|  <- thư mục đích được tô sáng
| ▓ 📄 index.html       2.1 KB     14:05 ▓       | ┗━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━┛|
| 📄 README.md          4.0 KB     Hôm qua        | ↪ current → releases/42   —   Hôm qua  lrwxrwx |
|                                               |  ┌───────────────────────────────────────┐     |
|                                               |  │ 📄×3  Tải lên → prod-api:/var/www/app/ │     |  <- nhãn đi theo con trỏ
|                                               |  │       public/   (4.7 MB) · Shift = Di chuyển│ |
|                                               |  └───────────────────────────────────────┘     |
|-----------------------------------------------+------------------------------------------------|
| 4 mục · 3 đã chọn (4.7 MB)                    | 3 mục · sftp deploy@10.0.4.12 · ed25519        |
+-----------------------------------------------+------------------------------------------------+
| ● 2 running | ⇅ 1 đang chuyển · 38% · 3.1 MB/s   | Ring Buffer: 680KB/2MB | ...                  |  <- status bar
+-----------------------------------------------------------------------------------------------+
```

##### 2.2. Ngăn Transfers (mở từ status bar `⇅` hoặc `Ctrl+Shift+J`)

```
+-----------------------------------------------------------------------------------------------+
| ⇅ TRUYỀN FILE                                   [Xóa mục đã xong] [⏸ Tạm dừng hàng đợi] [✕]   |
|-----------------------------------------------------------------------------------------------|
| ▾ Local ~/build → prod-api:/var/www/app/public     3 tệp · 4.7 MB      ██████░░░░ 62%  [✕]   |
|     ✓ index.html                 2.1 KB                                  Xong                  |
|     ⇡ app.js.map                 3.4 MB   ███████░░░ 71%  2.8 MB/s · còn 1s          [✕]       |
|     ⇡ app.js                     1.2 MB   ██░░░░░░░░ 18%                             [✕]       |
| ▸ prod-db:/var/backups/db.sql.gz → Local ~/Downloads     812 MB  ████████████ ✓ Xong 14:01      |
| ▸ prod-api:/etc/nginx → staging:/etc/nginx  ⇄ qua máy này   12 tệp   ✗ 1 lỗi   [↻ Thử lại]     |
|     ✗ nginx.conf   Permission denied (/etc/nginx/nginx.conf)                                   |
+-----------------------------------------------------------------------------------------------+
```

* Ngăn trượt lên từ status bar, cao 240px, kéo được mép trên. `Esc` đóng.
* Mỗi lần thả là **một job**; mở job (`▾`) để thấy từng tệp. Job xong được giữ tới khi bấm "Xóa mục đã xong" hoặc tắt app (không lưu DB).
* Thông báo toast khi job xong lúc ngăn đang đóng: "Đã tải lên 3 tệp tới prod-api" hoặc "1 tệp lỗi, xem ⇅".

#### 3. Nguồn kéo & Đích thả

| Kéo từ | Thả vào | Kết quả |
| :--- | :--- | :--- |
| Files pane (local) | Files pane (server) | **Tải lên** |
| Files pane (server) | Files pane (local) | **Tải xuống** |
| Files pane (server A) | Files pane (server B) | **Chuyển server → server**, stream qua máy này (không ghi tạm ra đĩa). Nhãn kéo ghi rõ `⇄ qua máy này`. |
| Files pane (server A) | Files pane (cùng server A, thư mục khác) | Copy/di chuyển phía server bằng SFTP (`rename` khi di chuyển, copy thì stream lại qua máy này). |
| Files pane (local) | Files pane (local) | Copy/di chuyển local. |
| Trình quản lý file của OS (Nautilus, Explorer, Finder) | Files pane server / local | Tải lên / copy local. |
| OS hoặc Files pane local | **Terminal SSH** | Tải lên vào **cwd của terminal** (chỉ khi server báo cwd), xong thì chèn đường dẫn ở xa đã quote vào dòng lệnh. Không biết cwd → hỏi bằng MOD-15 (PromptDialog), điền sẵn thư mục mặc định của host. |
| Files pane server A | Terminal SSH cùng server A | **Không truyền**, chỉ chèn đường dẫn ở xa vào dòng lệnh. |
| OS hoặc Files pane local | Terminal local | Giữ hành vi hiện tại: chèn đường dẫn (`formatDroppedPath`). |
| Files pane local | Ra ngoài cửa sổ app (trình duyệt, chat, trình quản lý tệp…) | **Chép** (kéo gốc của hệ điều hành, xem "Kéo ra ngoài" bên dưới). |
| Files pane server | Terminal local, hoặc kéo ra ngoài OS | **Chưa hỗ trợ** (con trỏ 🚫, nhãn giải thích). Tệp trên server chưa nằm trên đĩa máy này; cần tải về thư mục tạm trước. |

**Đích thả cụ thể trong Files pane:** thả lên **hàng thư mục** = vào thư mục đó; thả lên vùng trống = thư mục đang mở. Giữ chuột trên một hàng thư mục 800ms thì mở thư mục đó (spring-loaded) để thả sâu hơn.

#### 4. Quy tắc Tương tác
1. **Cơ chế kéo:**
   * **Kéo trong app** (Files pane → pane/terminal) dùng pointer events như kéo tab (`useTabDrag`), **không** dùng HTML5 DnD. Lý do: trên Windows, khi `dragDropEnabled` của Tauri bật (cần để nhận file từ OS), HTML5 DnD trong webview không chạy.
   * **Kéo từ OS vào** dùng `getCurrentWebview().onDragDropEvent()`:
     * `over` cho vị trí con trỏ (đơn vị **physical pixel**, chia `devicePixelRatio` trước khi `document.elementFromPoint`) để tô sáng đích.
     * `drop` cho danh sách đường dẫn tuyệt đối.
     * Một listener duy nhất ở `AppShell`, phát cho pane nằm dưới con trỏ.
   * Ngưỡng bắt đầu kéo: 4px. `Esc` trong lúc kéo = hủy.
2. **Copy hay di chuyển:**
   * Mặc định **copy**. Giữ `Shift` khi thả = **di chuyển**; nhãn kéo đổi ngay "Di chuyển".
   * Di chuyển giữa hai nơi khác nhau = copy toàn bộ thành công rồi mới xóa nguồn. Có tệp lỗi thì không xóa nguồn của tệp đó.
   * Kéo từ OS luôn là copy (không xóa file của người dùng ngoài app).
3. **Thả nhiều/thư mục lớn:** job bắt đầu bằng pha "Đang quét… 1.204 tệp · 380 MB" rồi mới truyền, để thanh tiến trình có tổng dung lượng thật.
4. **Xung đột tên:** tệp đích đã tồn tại thì mở MOD-20 cho tệp đầu tiên, có lựa chọn áp dụng cho các xung đột còn lại. Các tệp không xung đột vẫn chạy tiếp trong lúc chờ.
5. **Thao tác trong Files pane:**
   * Chọn: click, `Ctrl+click`, `Shift+click`, `Ctrl+A`, kéo khung chọn từ vùng trống.
   * Mở: nháy đúp/`Enter` vào thư mục; `Backspace` hoặc `[↑]` lên thư mục cha.
   * Nháy đúp vào **tệp** local thì mở bằng ứng dụng mặc định của OS. Tệp trên server thì không làm gì ở Giai đoạn 2 (tải về & mở để sau).
   * `F2` đổi tên tại chỗ, `Ctrl+Shift+N` tạo thư mục, `F5` làm mới, `Ctrl+H` bật/tắt file ẩn.
   * `Delete` mở MOD-13. Xóa **thư mục trên server** là xóa đệ quy, không có thùng rác, nên dùng kiểu nguy hiểm (nút đỏ, phải gõ tên thư mục khi xóa > 1 thư mục).
   * `Ctrl+C` / `Ctrl+V` giữa hai Files pane = kéo thả bằng bàn phím (bộ nhớ tạm nội bộ của app, không dùng clipboard OS).
6. **Menu chuột phải:** menu gốc của webview vẫn bị chặn toàn app. Files pane vẽ **menu riêng** (cùng mục với nút `⋯` của hàng): Mở · Tải xuống tới… · Tải lên vào đây… · Đổi tên · Xóa · Sao chép đường dẫn · Mở terminal tại đây.
7. **Hiển thị:**
   * Thư mục lên trước, sắp theo tên tự nhiên (`file2` < `file10`). Bấm tiêu đề cột để đổi kiểu sắp.
   * Danh sách > 500 mục dùng cuộn ảo.
   * Symlink hiện `↪ tên → đích`. Nháy đúp vào symlink thư mục thì đi theo. Khi **truyền**, symlink không được đi theo: tệp được bỏ qua, có cảnh báo trong job.
   * Tên không phải UTF-8 trên server hiện bằng ký tự thay thế `�` và khóa đổi tên.
   * Lỗi quyền (`Permission denied`) hiện ngay trong vùng danh sách với nút "Thử lại", không mở modal.
8. **Mất kết nối giữa chừng:** Files pane hiện banner giống terminal SSH. Job đang chạy chuyển "Tạm dừng – mất kết nối", tự tiếp tục khi kết nối lại; tệp đang ghi dở thì làm lại từ đầu.

#### 5. Động cơ Truyền File (Rust)
* **Hàng đợi:** tối đa 3 tệp song song mỗi kết nối, 6 tệp toàn app. Đọc/ghi theo khối 256 KB, pipeline nhiều request SFTP để không bị giới hạn bởi độ trễ mạng.
* **Ghi an toàn:** ghi vào `<tên>.cm-part` cạnh đích, xong mới `rename` đè. Hủy hoặc lỗi → xóa `.cm-part`. Tệp đích cũ không bao giờ bị hỏng dở.
* **Giữ thuộc tính:** giữ thời gian sửa đổi. Quyền (`chmod`) chỉ giữ khi truyền giữa hai server, hoặc lên server từ local Unix. Từ Windows lên thì dùng mặc định của server.
* **Sự kiện tiến trình:** gộp và phát tối đa 4 lần/giây mỗi job, để không đè lên kênh `pty-data`.
* **Tắt app khi đang truyền:** MOD-09 liệt kê job đang chạy. Chờ thì chờ tới hết `shutdown_timeout_secs`; thoát ngay thì hủy và dọn `.cm-part`.

| Lệnh IPC | Đầu vào | Kết quả / Ghi chú |
| :--- | :--- | :--- |
| `fs_list` | `location`, `path`, `show_hidden` | `FsEntry[] { name, kind, size, mtime, mode?, link_target? }` |
| `fs_home` | `location` | Thư mục home (local hoặc trên server) |
| `fs_mkdir` / `fs_rename` | `location`, đường dẫn | — |
| `fs_delete` | `location`, `paths[]`, `confirmed` | Đệ quy với thư mục |
| `fs_open_local` | `path` | Mở bằng ứng dụng mặc định của OS |
| `transfer_start` | `sources: {location, path}[]`, `dest: {location, path}`, `mode: 'copy' \| 'move'` | `job_id` |
| `transfer_resolve` | `job_id`, `item_id`, `action`, `apply_to_rest` | Trả lời MOD-20 |
| `transfer_cancel` / `transfer_retry` | `job_id`, `item_id?` | Cả job hoặc từng tệp |
| `transfer_list` / `transfer_clear_finished` | — | — |

Sự kiện: `transfer-progress`, `transfer-conflict`, `transfer-done`.

**Bảo vệ đường dẫn:**
* Mọi đường dẫn tới IPC đều là tuyệt đối và đã chuẩn hóa ở Rust.
* Tên tệp chứa `/`, `\0` hay đúng bằng `..` bị từ chối.
* Không có lệnh nào ghép đường dẫn vào chuỗi shell; mọi thao tác đi qua SFTP hoặc `std::fs`.

#### 6. Lộ trình Triển khai

| Giai đoạn | Phạm vi | Ghi chú |
| :--- | :--- | :--- |
| **1. SSH terminal** | SCR-07, MOD-17/18/19, migration 011, trait `TerminalIo`, `ssh_terminal_open`, lưu mật khẩu (keyring / SQLite mã hóa), banner mất kết nối | Dùng được ngay, chưa có file. |
| **2. Files & kéo thả** | Tab `kind: 'files'`, SCR-08, MOD-20, ngăn Transfers, `fs_*`, `transfer_*`, kéo từ OS vào, thả vào terminal SSH | Phần chính của yêu cầu kéo thả. |
| **3. Mở rộng** | Kéo **ra** OS cho tệp trên server (tải về thư mục tạm trước; tệp local đã kéo ra được bằng `tauri-plugin-drag`), tải về & mở tệp server, ProxyJump nhiều cấp, chạy Command/Group trên server (`command_definition.ssh_host_id`), resume tệp lớn | Đánh giá lại sau giai đoạn 2. |

**Trạng thái giai đoạn 2 (đã làm):**
* Backend: `src-tauri/src/files/` (thao tác file chung cho local và SFTP, hàng đợi truyền) và `src-tauri/src/ipc/files.rs` (lệnh `fs_*`, `transfer_*`, sự kiện `files://transfer-progress | transfer-conflict | transfer-done`).
  * Phiên SFTP mở trên kết nối SSH dùng chung, giữ lại 5 phút sau lần dùng cuối.
  * Mỗi lượt truyền chạy tối đa 3 tệp cùng lúc, toàn app tối đa 6.
  * Mỗi lượt chỉ mở một hộp thoại MOD-20 tại một thời điểm, nên "Áp dụng cho các xung đột còn lại" có tác dụng với các tệp đang chờ phía sau.
* Frontend:
  * Tab Files trong Workspace (nút **Tệp** trên thanh công cụ, `Ctrl+Shift+E`, hoặc menu `⋯ → Mở Trình Quản Lý File` ở SCR-07).
  * Ngăn Transfers mở bằng `⇅` trên thanh trạng thái hoặc `Ctrl+Shift+J`.
  * MOD-20 và thông báo ngắn khi một lượt truyền xong.
* Kéo thả: giữa hai Files pane (local ↔ server, server ↔ server) và từ trình quản lý file của hệ điều hành vào Files pane.

**Giai đoạn 3 (đã làm 2 phần):**
* **Sửa tệp server & tự lưu ngược** (`src-tauri/src/files/edit.rs`):
  * Mở tệp trên server thì tải bản sao về thư mục tạm `command-manager-edit/` rồi theo dõi bản sao đó.
  * Khi tệp ngừng thay đổi một nhịp (~1 giây) thì tải lên lại qua `.cm-part` và giữ quyền của tệp gốc.
  * Nếu tệp trên server đổi kể từ lúc mở thì không ghi đè: báo `conflict`, người dùng bấm "Ghi đè" (`fs_edit_push` với `force`).
  * Ngăn Transfers có mục "Tệp đang sửa": tải lên ngay, ghi đè, ngừng theo dõi (xóa bản sao).
  * Sự kiện `files://remote-edit`; lệnh `fs_edit_list`, `fs_edit_push`, `fs_edit_stop`.
* **Chạy lệnh / nhóm trên server:**
  * Một lệnh có **nhiều nơi chạy** (migration `015`, bảng `command_target`: `local` và/hoặc id máy chủ; không có dòng nào = chỉ máy này). MOD-02 có danh sách tích chọn "Nơi chạy".
  * Lệnh có từ hai nơi chạy trở lên: bấm chạy sẽ mở **RunTargetModal** ("Chạy … ở đâu?", phím 1–9 / ↑↓ Enter / Esc). Lệnh chỉ có một nơi chạy thì chạy ngay. `command_run` nhận thêm `target`.
  * "Khởi động lại" chạy lại ở nơi lần trước; không biết nơi lần trước thì hỏi trước khi dừng lệnh.
  * Nhóm: mỗi thành viên có thể ghim nơi chạy (`group_membership.run_target`), để trống thì dùng mặc định (máy này nếu được phép, không thì máy chủ đầu tiên).
  * Xóa máy chủ thì trigger gỡ máy chủ đó khỏi danh sách nơi chạy của lệnh và khỏi nơi chạy đã ghim trong nhóm.
  * Lệnh của migration `014` (một máy chủ duy nhất) được chuyển thành lệnh có đúng một nơi chạy là máy chủ đó.
  * Lệnh chạy bằng kênh exec có PTY, qua shell đăng nhập của server, `cd` vào thư mục mặc định của host nếu có. Host "OpenSSH hệ thống" chạy `ssh -t host 'lệnh'`.
  * Dùng chung run_session / run_event, trạng thái, ring buffer, nút dừng. Mất kết nối = mã thoát 255.
  * Nhóm lệnh trộn được lệnh local và remote.
  * `command_run` thành lệnh async: lệnh remote có thể chờ hộp thoại đăng nhập mà không khóa luồng chính.
  * Dừng nhóm (`session_stop`) dừng lệnh remote qua kênh SSH, không gửi tín hiệu tới PID 0.
  * Lịch sử ghi lệnh remote với shell_kind `ssh`, không lẫn vào gợi ý local.
* **Jump host nhiều cấp:**
  * Jump host có thể tự đi qua jump host khác, tối đa 5 chặng (`ssh_hosts::MAX_JUMP_HOPS`). Mỗi chặng là một kết nối dùng chung, giữ mở khi còn host phía sau dùng nó.
  * Khi lưu: đi ngược chuỗi để chặn vòng lặp, jump host dùng OpenSSH hệ thống, và chuỗi quá dài (tính cả các host đang đi qua host được sửa).
  * Khi kết nối: `SshManager` mang theo danh sách host đang chờ, báo lỗi "vòng lặp" thay vì treo nếu DB lỡ có vòng (ví dụ khôi phục bản sao lưu cũ).
  * Host OpenSSH hệ thống: `-J a@x:22,b@y:22` theo thứ tự đi qua.
  * Danh sách máy chủ hiện cả chuỗi: `Jump: bastion → inner`.
* **Chép tiếp tệp lớn:**
  * Lượt chép một tệp thất bại mà không phải do người dùng hủy thì giữ lại `.cm-part` và nơi đích đã chọn ở MOD-20, nên lần thử lại không hỏi lại.
  * Khi thử lại (tự thử lại 3s / 10s / 30s hoặc nút "Thử lại"): nếu tệp nguồn còn đúng kích thước và thời gian sửa như lúc quét, chép tiếp từ `kích thước .cm-part − 1 MiB`; ngược lại chép từ đầu.
  * Lùi 1 MiB vì SFTP gửi tối đa ~512 KiB chưa được xác nhận; khi mất kết nối, đoạn cuối của part có thể có lỗ.
  * Dòng tệp trong ⇅ ghi "chép tiếp từ …" (`ItemSnapshot.resumed_from`).
  * "Xóa mục đã xong" xóa luôn các `.cm-part` còn sót của lượt lỗi; server đang không kết nối thì bỏ qua (không mở đăng nhập).
  * Chỉ trong một phiên app: tắt app thì không chép tiếp được nữa.
* **Chọn nhiều bằng kéo vùng:** nhấn vào khoảng trống của danh sách, hoặc vào phần trống của một hàng (cột Kích thước/Sửa đổi, khoảng sau tên), rồi kéo để vẽ khung chọn; mọi hàng chạm khung được chọn. Nhấn vào **biểu tượng hoặc tên tệp** thì kéo chính tệp đó (như trước). Giữ Ctrl/Shift/Cmd để cộng thêm vào vùng đã chọn; `Esc` hủy khung; kéo ra mép trên/dưới thì danh sách tự cuộn. Di chuyển dưới 4px vẫn tính là click đơn. Dùng được cả với Files pane trên server.
* **Kéo ra ngoài ứng dụng:** kéo tệp (hoặc nhiều tệp đang chọn) của Files pane **local** ra khỏi cửa sổ app thì chuyển sang kéo gốc của hệ điều hành (`tauri-plugin-drag`, quyền `drag:default`), thả vào trình duyệt, chat, trình quản lý tệp… sẽ **chép** tệp. Kéo trong app vẫn dùng pointer events như trên; hình kéo là thẻ tệp kèm số lượng. Tệp trên server chưa hỗ trợ. Chip "Kéo N mục ra ngoài" ở chân pane vẫn còn như đường dự phòng (kéo HTML5 gốc, `text/uri-list` mã hóa từng đoạn).
  * Giới hạn đã biết: trên Linux plugin ghép `file://` + đường dẫn **không mã hóa phần trăm**, nên tên tệp chứa `%`, `#` hay `?` có thể bị app đích đọc sai; dùng chip làm đường dự phòng cho các tên đó. Trên Wayland, việc bắt đầu kéo gốc phụ thuộc vào mutter/GTK nhận được lần nhấn chuột gần nhất.
* Chưa làm: template chạy trên server, nhập `ProxyJump` từ `~/.ssh/config` thành jump host.

**Bổ sung để hoàn thiện giai đoạn 2:**
* **Thả vào terminal** (kéo trong app hoặc từ hệ điều hành):
  * Terminal local: chèn đường dẫn đã quote.
  * Terminal SSH, tệp đã nằm trên cùng server: chèn đường dẫn ở xa.
  * Terminal SSH, tệp ở nơi khác: tải lên thư mục shell đang đứng, rồi chèn đường dẫn. Thư mục đó lấy từ OSC 633 `P;Cwd` hoặc OSC 7 (`file://host/path`, nhiều distro bật sẵn); không có thì dùng home.
  * Kéo tệp trên server vào terminal local thì bị chặn, kèm giải thích.
* **Mở tệp trên server:** tải bản sao về thư mục tạm (`command-manager-open/`, tối đa 256 MB) rồi mở bằng ứng dụng mặc định. Sửa bản sao không tự lưu ngược lên server; thông báo nhắc kéo tệp ngược lên.
* **Mất kết nối khi đang truyền:**
  * Lượt truyền thất bại trong lúc không có kết nối tới server được đánh dấu `connection_lost`.
  * Giao diện tự gọi `transfer_retry` sau 3s, 10s và 30s (lần thử đầu sẽ mở lại kết nối, có thể hỏi mật khẩu).
  * Hủy tay hoặc hết 3 lần thì dừng.
  * Tệp đang chép dở được chép lại từ đầu.
* **Phím trong Files pane** vào registry với phạm vi mới `files` (độ ưu tiên 3, hoạt động khi focus trong Files pane và không ở ô nhập):
  * `files.rename` F2, `files.refresh` F5, `files.newFolder` Ctrl+Shift+N, `files.toggleHidden` Ctrl+H, `files.selectAll` Ctrl+A, `files.copyPath` Ctrl+Shift+C.
  * Enter / Backspace / Delete là phím cố định 🔒.
  * Backend `SCOPES` đã có `files`.

---

### Màn hình 9: SCR-09 — Agent Studio: Điều phối Đa Agent Phân cấp (Hierarchical Multi-Agent Orchestration)

#### 1. Mục đích & Vai trò
* Mở một thư mục dự án (git repo), giao một yêu cầu, rồi để một **đội AI CLI** đi từ thiết kế đến triển khai:
  * một **leader** thiết kế, chia task, review;
  * nhiều **worker** viết code, mỗi worker một vai (Backend, Frontend, Test…).
* CLI nào làm leader, CLI nào làm worker là **do người dùng chọn**, không cố định Claude. CLI hỗ trợ sẵn: `claude`, `codex`, `agy` (Google Antigravity), `cursor-agent` (Cursor CLI, bí danh `agent`), `gemini`.
* Người dùng giữ quyền quyết định ở hai **cổng duyệt**: duyệt thiết kế + kế hoạch trước khi viết code, và duyệt trước khi merge vào nhánh gốc. Giữa hai cổng, app tự chạy.
* Không push, không đụng nhánh gốc trước cổng 2.
* **Stitch Screen Reference:** Screen ID `76d6c60c70f84a4cb574bcef8d0692e4` tại Project `14914224436748087443`.

#### 2. Quyết định Kỹ thuật (chốt trước khi triển khai)
| Vấn đề | Quyết định | Lý do |
|---|---|---|
| Ai điều phối | **App** (state machine trong Rust, trạng thái trong SQLite). Leader là CLI được gọi ở các bước Thiết kế / Kế hoạch / Review / Phân loại lỗi. | Quy trình đoán trước được, dừng/tiếp tục được sau khi tắt app, không phụ thuộc leader có nhớ quy trình hay không. Đổi leader = đổi adapter. |
| Cách chạy CLI | **Headless**, mỗi lượt là một tiến trình: `claude -p`, `codex exec`, `agy -p`, `cursor-agent -p --trust --workspace <worktree>`. Output dạng stream-json được app đọc (kết quả, session id, token) và đồng thời hiển thị ở **tab xem trực tiếp** trong Workspace. | Biết chắc khi nào agent xong và kết quả là gì; vẫn quan sát được. |
| Dự án nhiều repo | Dự án là **một thư mục**: một git repo, hoặc một thư mục chứa nhiều repo của cùng một cụm (`fe/`, `be/`, `docs/`…; dò tới 2 cấp, bỏ qua thư mục ẩn, `node_modules`, `target`…). Leader làm việc ở thư mục cha (chỉ đọc). Không gian làm việc của task / nhánh tích hợp giữ đúng bố cục đó: mỗi repo một worktree cùng tên nhánh `cm/<run>/<task>`. Task ghi các repo nó thay đổi (`repos`); scope và diff tính từ thư mục dự án (`be/src/...`). Thiết lập (nhánh gốc, lệnh chuẩn bị, lệnh kiểm tra) theo từng repo. Cổng 2 kiểm tra mọi repo có thay đổi trước rồi mới merge từng repo. | Một sản phẩm thường gồm nhiều repo; buộc phải là một repo thì không dùng được. |
| Kết quả có cấu trúc | Bước của leader bắt buộc trả JSON theo schema: `claude --json-schema`, `codex exec --output-schema <file>`, `agy --json-schema`. `cursor-agent` chưa có cờ schema: app đưa schema vào prompt và tách JSON từ câu trả lời. Mọi CLI đều được app kiểm tra lại; sai schema thì nhắc lại 1 lần kèm lỗi, sau đó báo người dùng. | Không phải đoán từ văn bản tự do. |
| Tiếp tục ngữ cảnh | Lưu session id của từng agent cho từng task. Sửa sau review = gọi lại **đúng phiên đó**: `claude -p --resume <id>`, `codex exec resume <id>`, `agy -p --conversation <id>`, `cursor-agent -p --resume <chatId>` (app có thể tạo trước phiên bằng `cursor-agent create-chat` để biết id ngay từ đầu). | Worker nhớ nó đã làm gì. |
| Cô lập | Mỗi task một **git worktree** + nhánh riêng `cm/<run>/<task>`, tách từ nhánh tích hợp `cm/<run>/integration`. Worktree của task là **ô** (`<data_dir>/agents/wt/<run>/slot-N`): task merge xong thì ô rời nhánh (detach) và được giao cho task kế tiếp (`checkout --force` + `clean -fd`, giữ tệp bị ignore như `node_modules`). Leader giữ **worktree tích hợp** `_integration`: merge task, kiểm tra tích hợp, push / tạo PR (hook pre-push chạy ở đây, đúng code được push), Push bằng AI đều làm trong đó. Lệnh chuẩn bị chỉ chạy lại khi worktree chưa chạy lần nào, lệnh đổi, hoặc một tệp khai báo dependency (`package.json`, lockfile, `composer.*`, `Cargo.*`, `go.mod`, `pyproject.toml`…) đổi kể từ lần chạy trước; dấu ghi trong thư mục git riêng của worktree (`cm-setup.json`). Kết thúc lượt chạy (merge / giữ nhánh / PR) **giữ** worktree cho lần push và làm tiếp sau; nút **Dọn worktree** (lượt đã kết thúc), *Bỏ lượt* và *Xóa* mới xóa. Worktree nằm ngoài repo nên không lọt vào file watcher, `rg`, dev server của người dùng. | Worker không ghi đè nhau; dependency cài một lần cho mỗi ô và cho leader, không cài lại ở mỗi task hay mỗi lần push. |
| Commit | **App commit**, không để agent commit: sau khi worker xong, app `git add -A && git commit` trong worktree với message `cm(<task>): <tiêu đề>`. Merge vào nhánh tích hợp cũng do app làm (`--no-ff`). | Lịch sử sạch, đoán trước được; agent không cần quyền git. |
| Quyền | Hồ sơ quyền theo **bước**, không theo agent: <br>• *Chỉ đọc* (Thiết kế, Kế hoạch, Review): `claude --permission-mode plan`, `codex -s read-only`, `agy --mode plan`, `cursor-agent --mode plan`. <br>• *Ghi trong worktree* (Triển khai, Sửa): `claude --permission-mode acceptEdits` + danh sách lệnh được phép, `codex -s workspace-write`, `agy --mode accept-edits` + `permissions.allow`, `cursor-agent -p --sandbox enabled` + `permissions` (allow/deny, ví dụ `Shell(git)`) trong `.cursor/cli.json` của worktree. <br>• *Tự duyệt mọi thứ* (`--dangerously-*`, `--yolo`, `cursor-agent --force`): **tắt mặc định**, bật riêng từng agent với cảnh báo đỏ. | Mọi repo mã nguồn mở đã xem đều bật bỏ qua quyền mặc định; app không làm vậy. |
| Kiểm tra code | Mỗi dự án khai báo **lệnh kiểm tra** (ví dụ `cargo test`, `pnpm build`, `pnpm lint`) và **lệnh chuẩn bị worktree** (ví dụ `pnpm install`). App tự chạy chúng; leader nhận kết quả khi review. | Review dựa trên bằng chứng chứ không chỉ đọc diff. |
| Riêng Cursor CLI | `cursor-agent -p` **mặc định đã có quyền ghi tệp và chạy shell** (chỉ bị giới hạn bởi cấu hình permissions). Vì vậy: bước chỉ đọc luôn thêm `--mode plan`; bước ghi luôn bật `--sandbox enabled` và app ghi `.cursor/cli.json` với danh sách deny mặc định vào worktree. Không dùng `-w/--worktree` của Cursor (worktree do app quản lý, truyền bằng `--workspace`). Cần `--trust` để không bị hỏi tin cậy thư mục khi chạy headless. Kiểm tra đăng nhập bằng `cursor-agent status`. | Tránh trường hợp Cursor ghi ra ngoài phạm vi khi người dùng tưởng bước đó chỉ đọc. |
| Không có MCP ở phiên bản đầu | Leader không tự gọi worker. Chế độ "leader tự điều phối qua MCP" để giai đoạn sau (§9). | Ít thành phần, dễ kiểm soát. |

#### 3. Vòng đời một lượt chạy (Run)
```
 Yêu cầu ──► [0 Nghiên cứu] ──► ⛩ CỔNG 0 ──► [1 Thiết kế] ──► [2 Kế hoạch] ──► ⛩ CỔNG 1 ──► [3 Triển khai] ⇄ [4 Review] ──► [5 Tích hợp] ──► ⛩ CỔNG 2 ──► Merge local / PR
            leader, đọc       người dùng    leader, đọc      leader, JSON       người dùng    worker, ghi      leader, đọc     app + leader       người dùng
```
0. **Nghiên cứu & QA (Tùy chọn / Tự động):** leader tìm hiểu codebase, các file liên quan, kiểm tra câu hỏi làm rõ nếu yêu cầu chưa rõ ràng; xuất báo cáo tìm hiểu (Research report).
   * **⛩ Cổng 0 — Duyệt nghiên cứu & QA (MOD-24):** Người dùng trả lời câu hỏi của leader hoặc duyệt báo cáo để sang bước Thiết kế.
1. **Thiết kế** (leader, chỉ đọc, cwd = repo): đọc code + `AGENTS.md`/`CLAUDE.md` nếu có. Trả về tài liệu thiết kế (markdown): phạm vi, kiến trúc, **API contract / kiểu dữ liệu dùng chung**, rủi ro.
2. **Kế hoạch** (leader, cùng phiên): trả JSON danh sách task:
   ```json
   { "tasks": [ { "key": "api-users", "title": "...", "role": "backend",
                  "description": "...", "acceptance": ["..."],
                  "scope": ["src-tauri/src/users/**"], "depends_on": ["schema"] } ] }
   ```
   App gán agent theo bảng **vai → CLI** của lượt chạy (đổi tay được ở cổng 1).
3. **⛩ Cổng 1 — Duyệt thiết kế & kế hoạch (MOD-22):** sửa task, đổi agent, thêm/xóa task, hoặc gửi góp ý để leader làm lại bước 1–2 (cùng phiên). Bấm *Duyệt & Triển khai* để tiếp.
4. **Triển khai:** bộ lập lịch chạy các task có đủ phụ thuộc (đã merge vào nhánh tích hợp):
   * tạo worktree từ HEAD nhánh tích hợp → chạy lệnh chuẩn bị → gọi worker với prompt gồm: thiết kế, contract, task, tiêu chí chấp nhận, phạm vi tệp;
   * worker xong → app commit → chạy lệnh kiểm tra trong worktree.
   * Worker thoát mã 0 mà **không thay đổi tệp nào** = task lỗi "Không có thay đổi" (bắt trường hợp agent bị từ chối quyền nhưng vẫn báo thành công, như `agy -p`).
   * Tệp sửa ngoài `scope` → cảnh báo trong Task Inspector & review, không chặn.
   * Hai task có `scope` chồng nhau không chạy song song.
5. **Review** (leader, chỉ đọc, phiên review riêng cho mỗi task): nhận diff + kết quả kiểm tra, trả JSON:
   ```json
   { "verdict": "approved" | "changes_requested",
     "summary": "...", "comments": [ { "file": "...", "line": 42, "issue": "...", "severity": "must|should" } ] }
   ```
   * `changes_requested` → gửi góp ý vào **đúng phiên của worker** → commit mới → review lại. Tối đa N vòng (mặc định 3), quá thì task chuyển "Cần người xem".
   * `approved` → app merge nhánh task vào nhánh tích hợp. Xung đột merge → nhờ worker giải quyết trong worktree của nó (rebase lên nhánh tích hợp), không được thì "Cần người xem".
6. **Tích hợp:** khi mọi task xong, chạy lệnh kiểm tra trên nhánh tích hợp. Lỗi → leader phân loại thành task sửa (quay lại bước 4) hoặc báo người dùng.
7. **⛩ Cổng 2 — Duyệt merge & Mở PR (MOD-23):** tóm tắt toàn bộ diff, kết quả kiểm tra, chi phí. Chọn:
   * *Merge vào `<nhánh gốc>`* (local, `--no-ff`, không push);
   * *Push & tạo PR* hoặc *Push lên PR hiện tại* (qua MOD-31);
   * *Giữ nhánh* `cm/<run>/integration` để tự xem/tạo PR;
   * *Bỏ lượt chạy* (xóa worktree + nhánh, có xác nhận).

**Dừng / tiếp tục:** *Tạm dừng* chờ các agent đang chạy xong lượt hiện tại rồi dừng; *Dừng ngay* kết thúc tiến trình (task về "Chờ", worktree giữ nguyên). Tắt app khi đang chạy = tạm dừng; mở lại thì lượt chạy hiện "Đã tạm dừng — Tiếp tục".

**Giới hạn an toàn mỗi lượt chạy (MOD-25):** số agent song song (mặc định 2), thời gian tối đa mỗi lượt gọi (mặc định 20 phút), tổng số lượt gọi, số vòng review, ngưỡng ngân sách USD. Chạm giới hạn → tạm dừng và hỏi.

#### 4. Wireframe Chi tiết (Bản thiết kế Tinh chỉnh Toàn diện)
Vào màn hình: mục **Agent Studio** ở thanh điều hướng; chuột phải thư mục trong Files pane local → *Mở Agent Studio tại đây*; Command Palette `Agent Studio: Mở thư mục…`; nút ở tab terminal local (dùng cwd hiện tại).

```
+----------------------------------------------------------------------------------------------------------------------------------------+
| 🤖 Agent Studio  📁 ~/projects/shop (3 repo · 1 cần chú ý)      [Đổi thư mục ▾]    [Đội & CLI]    [+ Lượt mới]                         |
+--------------------------+-------------------------------------------------------------------------------------------------------------+
| LƯỢT CHẠY / RUNS (3 act) |  ⑂ "Thêm giỏ hàng có mã giảm giá" [✎]  [Leader: codex] [3 repo ← cm/7f3a/integration] [⏱ 14m20s]             |
| ● Giỏ hàng       Review  |    [⛩ Mở Cổng 2] [⏸ Tạm dừng] [⏹ Dừng ngay] [Báo cáo QA] [Chat leader] [Thiết lập] [Bỏ lượt] [Làm tiếp] [Xóa] |
| ✓ Đăng nhập OAuth Đã merge|  ── Mô tả yêu cầu ──────────────────────────────────────────────────────────── [✎ Sửa] [Thu gọn / Xem hết ▾]  |
| ⏸ Báo cáo PDF   Tạm dừng |  "Thêm giỏ hàng có mã giảm giá, áp dụng khi thanh toán; cập nhật backend api và frontend giao diện vue..."  |
|                          |  ────────────────────────────────────────────────────────────────────────────────────────────────────────── |
|                          |  ① QA (⛩0) ✓ ─ ② Thiết kế ✓ ─ ③ Kế hoạch ✓ ─ ⛩1 ✓ ─ ④ Triển khai ● ─ ⑤ Tích hợp ─ ⛩2                        |
|                          |  ⑂ PR #142: shop/pull/142 (3 commit chưa push)  [Push lên PR] [--no-verify] [Push bằng AI] [Verify PR]      |
|                          |  ┌────────────────────────────────────────────────────────────────────────────────────────────────────────┐ |
|                          |  │ MÃ TRẬN PHÂN CHIA VÀ THỰC THI NHIỆM VỤ     Song song tối đa: 2 worker     [Giao lại 1 task lỗi]        │ |
|                          |  ├──────────┬──────────────────────────┬───────────┬─────────┬──────────────────────┬─────────┬──────────────┤ |
|                          |  │ Task     │ Repos                    │ Vai       │ Agent   │ Trạng thái           │ Vòng    │ ± Diff       │ |
|                          |  ├──────────┼──────────────────────────┼───────────┼─────────┼──────────────────────┼─────────┼──────────────┤ |
|                          |  │ schema   │ be                       │ backend   │ codex   │ ✓ Đã merge           │ 1       │ +82 / -12    │ |
|                          |  │ api-cart │ be, docs                 │ backend   │ codex   │ ● Review (2/3)       │ 2       │ +240 / -35   │ |
|                          |  │ ui-cart  │ fe (tiếp #1)             │ frontend  │ agy     │ ● Đang làm           │ 1       │ +95 / -8     │ |
|                          |  │ e2e      │ test                     │ test      │ claude  │ ○ Chờ api-cart       │ –       │ –            │ |
|                          |  └──────────┴──────────────────────────┴───────────┴─────────┴──────────────────────┴─────────┴──────────────┘ |
|                          |                                                                                                             |
|                          |  ╭── Task Inspector: api-cart ── [Agent: codex · sonnet] [Worktree: slot-1] [Vòng 2/3] ────────────────────╮ |
|                          |  │ Toolbar: [Xem log reviewer] [Xem diff] [Mở trong Files] [Terminal tại worktree]                         │ |
|                          |  │ Mô tả: API giỏ hàng và áp dụng giảm giá — Viết endpoint POST /cart/apply-coupon                         │ |
|                          |  │ ⚠ Review vòng 2: ✗ Cần sửa — "Thiếu kiểm tra coupon hết hạn" (must) src/cart.rs:88                      │ |
|                          |  │ Ghi chú bàn giao: Đã xuất hàm validate_coupon() trong cart_service.rs để bên UI dùng lại                │ |
|                          |  │ ── Kiểm tra tự động (Verification Checks):                                                              │ |
|                          |  │   [cargo test (1.4s) ✓]   [pnpm build (3.2s) ✓]   [pnpm lint (0.8s) ✓]                                    │ |
|                          |  │ ── Cảnh báo Phạm vi (Scope Guard — Tự động bọc chống tràn):                                             │ |
|                          |  │   ⚠ Sửa ngoài scope khai báo (2 tệp):                                                                    │ |
|                          |  │   [ 📄 be/src/main.rs ]   [ 📄 docs/architecture/api_spec.yaml (rê chuột xem path đầy đủ...) ]             │ |
|                          |  │ ── Diff Snippet Preview: be/src/cart.rs (Modified)                         [Xem toàn bộ diff →]          │ |
|                          |  │   @@ -42,6 +42,12 @@ pub fn apply_coupon(cart: &mut Cart, code: &str) {                                  │ |
|                          |  │   +   if coupon.is_expired() { return Err(CartError::CouponExpired); }                                   │ |
|                          |  │   Footer: [Giao lại agent khác ▾] [Bỏ qua review] [Review lại] [Thử lại] [⚡ Yêu cầu agent sửa lại ngay]    │ |
|                          |  ╰────────────────────────────────────────────────────────────────────────────────────────────────────────╯ |
|                          |                                                                                                             |
|                          |  ╭── Hoạt động agent (Agent Activity) ─────────────────────────────────────────────────────────────────────╮ |
|                          |  │ ● 8 lượt gọi • codex đang chạy…      [⊞ Lưới] [☰ Danh sách]   [Thu gọn / Mở hết]   [Terminal / Nhật ký] │ |
|                          |  │ ┌───────────────────────────────┐ ┌───────────────────────────────┐ ┌────────────────────────────────┐  │ |
|                          |  │ │ ▾ Leader · codex (đang review)│ │ ▸ schema · codex (✓ đã merge) │ │ ▸ ui-cart · agy (▸ mở để xem log)│  │ |
|                          |  │ │ $ codex exec --output-schema  │ │   [Thu gọn - Tiết kiệm RAM]   │ │   [Chỉ tải log khi mở rộng]    │  │ |
|                          |  │ │ Streaming review JSON...      │ │                               │ │                                │  │ |
|                          |  │ └───────────────────────────────┘ └───────────────────────────────┘ └────────────────────────────────┘  │ |
|                          |  ╰────────────────────────────────────────────────────────────────────────────────────────────────────────╯ |
+--------------------------+-------------------------------------------------------------------------------------------------------------+
| Chi phí lượt này: 412k token · ~$3.10  ·  Agent đang chạy 1/2  ·  Đã gọi 9/60 lượt  ·  Hạn mức 5h: 62%                                |
+----------------------------------------------------------------------------------------------------------------------------------------+
```

#### 4b. Quy chuẩn Chống Vỡ Giao Diện (Layout Integrity & Overflow Handling)
Do đặc thù của quy trình đa agent đa repo, nhiều trường dữ liệu có độ dài rất lớn gây vỡ layout nếu không được kiểm soát chặt chẽ:
1. **Phạm vi tệp (Scope Guard) — Giải pháp chống tràn dứt điểm:**
   * **Vấn đề cũ:** Nhét cảnh báo `Phạm vi: ⚠ Sửa ngoài scope: file1, file2, file3...` vào lưới 3 cột cứng (`repeat(3, 1fr)`). Khi đường dẫn tệp dài hoặc có nhiều tệp, cột bị đẩy căng phồng làm vỡ toàn bộ chiều ngang của Task Inspector.
   * **Giải pháp mới:**
     * Tách riêng khối **Kiểm tra tự động** (các lệnh test) thành hàng flex-wrap co giãn (`display: flex; flex-wrap: wrap; gap: 8px;`).
     * Khối **Cảnh báo Phạm vi (Scope Guard)** chiếm trọn bề ngang riêng (`grid-column: 1 / -1` hoặc full width block).
     * Mỗi tệp ngoài scope được bọc thành một tag pill độc lập (`.scope-pill font-mono`). Pill có `max-width: 260px; text-overflow: ellipsis; white-space: nowrap; overflow: hidden;` kèm thuộc tính `title` hiển thị đường dẫn đầy đủ khi rê chuột.
     * Container của danh sách pill có `display: flex; flex-wrap: wrap; gap: 6px; align-items: center;`.
2. **Đường dẫn Multi-Repo & Nhánh Tích hợp:**
   * Khi dự án có nhiều repo (vd 5–10 repo), danh sách nhánh `base_branch` không nối chuỗi thành 1 dòng text dài vô tận.
   * Header và Modal Cổng 2 dùng `.branch-route-box` có `max-height: 60px; overflow-y: auto; flex-wrap: wrap;` và nút Close `[X]` được gắn `flex-shrink: 0` để không bao giờ bị đẩy mất.
3. **Tiêu đề Lượt chạy & Yêu cầu (Prompt):**
   * Tiêu đề lượt chạy (`run.title`) giới hạn tối đa 2 dòng hiển thị (`-webkit-line-clamp: 2; overflow: hidden; text-overflow: ellipsis; word-break: break-word;`).
   * Mô tả yêu cầu gốc (`run.request`) có nút bật/tắt **"Thu gọn / Xem toàn bộ"** khi văn bản dài hơn 140 ký tự hoặc chứa nhiều dòng xuống hàng.
4. **Hiệu năng & Tài nguyên Terminal (Lazy Loading):**
   * Để tránh giật lag UI khi lượt chạy có hàng chục task và invocation, các Terminal Lane **mặc định đóng ban đầu** (chỉ mở tự động các agent đang chạy `running`).
   * Terminal chỉ fetch log từ IPC và dựng xterm DOM khi người dùng chủ động mở rộng (`v-if="!isCollapsed"`), đóng lại sẽ unmount và giải phóng bộ nhớ WebGL/xterm ngay lập tức.
* **Tab xem trực tiếp:** mỗi lượt gọi agent mở (hoặc tái dùng) một tab chỉ-xem trong Workspace, tên `🤖 codex · api-cart · vòng 2`. Nội dung là stream-json đã định dạng: lời agent, lệnh nó chạy, tệp nó sửa, kết quả. Tab tồn tại sau khi agent xong để đọc lại.
* **Tab "Đội & CLI"** (cài đặt của SCR-09):
  * phát hiện CLI đã cài (`which` + `--version`), trạng thái đăng nhập nếu kiểm tra được;
  * mỗi CLI: model mặc định, effort, hồ sơ quyền, danh sách lệnh được phép, nút *Thử* (gọi 1 prompt ngắn, đo thời gian);
  * **Đội mẫu**: bộ leader + bảng vai → CLI lưu lại để dùng nhanh (ví dụ "Claude lãnh đạo, Codex backend, Agy frontend").
* **Thiết lập dự án** (lưu theo thư mục): nhánh gốc, lệnh chuẩn bị worktree, lệnh kiểm tra, ghi chú cho mọi agent (thêm vào prompt).

#### 5. Trạng thái Task
`Chờ` (chưa đủ phụ thuộc) → `Sẵn sàng` → `Đang làm` → `Kiểm tra` → `Review` → (`Đang sửa` ⇄ `Review`) → `Đã duyệt` → `Đã merge`.
Nhánh phụ: `Lỗi` (agent lỗi / hết giờ / không thay đổi gì — *Thử lại*, *Giao agent khác*), `Xung đột merge`, `Cần người xem` (hết vòng review), `Bỏ qua`.

#### 6. Dữ liệu & IPC
```sql
CREATE TABLE agent_project (id TEXT PRIMARY KEY, path TEXT UNIQUE NOT NULL, base_branch TEXT,
  setup_cmd TEXT, check_cmds TEXT /* JSON array */, notes TEXT, team_id TEXT, created_at TEXT);
CREATE TABLE agent_team (id TEXT PRIMARY KEY, name TEXT, leader_cli TEXT, roles TEXT /* JSON {role: cli} */);
CREATE TABLE agent_cli_profile (cli TEXT PRIMARY KEY, model TEXT, effort TEXT, allow TEXT /* JSON */,
  bypass_permissions INTEGER NOT NULL DEFAULT 0, extra_args TEXT);
CREATE TABLE agent_run (id TEXT PRIMARY KEY, project_id TEXT REFERENCES agent_project(id) ON DELETE CASCADE,
  request TEXT, leader_cli TEXT, roles TEXT, stage TEXT, status TEXT, design_md TEXT,
  leader_session TEXT, limits TEXT /* JSON */, base_commit TEXT, created_at TEXT, finished_at TEXT);
CREATE TABLE agent_task (id TEXT PRIMARY KEY, run_id TEXT REFERENCES agent_run(id) ON DELETE CASCADE,
  key TEXT, title TEXT, role TEXT, cli TEXT, description TEXT, acceptance TEXT, scope TEXT,
  depends_on TEXT, status TEXT, round INTEGER DEFAULT 0, worker_session TEXT, branch TEXT,
  worktree TEXT, last_review TEXT /* JSON */, sort_order INTEGER);
CREATE TABLE agent_invocation (id TEXT PRIMARY KEY, run_id TEXT, task_id TEXT, cli TEXT, step TEXT,
  session_id TEXT, argv TEXT, started_at TEXT, finished_at TEXT, exit_code INTEGER,
  input_tokens INTEGER, output_tokens INTEGER, cost_usd REAL, log_path TEXT);
```
* Log đầy đủ của mỗi lượt gọi ghi ra `data_dir/agents/<run>/<invocation>.jsonl` (không nhét vào SQLite).
* Rust: module `agents/` gồm `adapter.rs` (trait `CliAdapter`: `argv(step, prompt, cwd, resume, schema, profile)`, `parse(line) -> AgentEvent`), `adapters/{claude,codex,agy,cursor,gemini}.rs`, `git.rs` (worktree, commit, diff, merge), `scheduler.rs`, `run.rs` (state machine). Tiến trình agent chạy qua process manager hiện có (dừng được, ring buffer cho tab xem).
* IPC: `agents_detect`, `agents_profile_get/save`, `agents_team_*`, `agents_project_open/save`, `agents_run_start/pause/resume/stop/discard`, `agents_gate_approve/revise`, `agents_task_update/retry/reassign/skip`, `agents_diff`, `agents_merge`.
* Sự kiện: `agents:run` (stage/status), `agents:task`, `agents:invocation` (bắt đầu/kết thúc/token), `agents:gate` (mở MOD-22/23).

#### 7. Rủi ro & Cách giảm
| Rủi ro | Cách giảm |
|---|---|
| CLI đổi tham số giữa các phiên bản | Adapter ghi phiên bản đã kiểm; khi phát hiện bản khác, chạy *Thử* tự động và cảnh báo nếu hỏng. |
| Agent bị từ chối quyền nhưng vẫn "thành công" | Luật "không có thay đổi = lỗi"; hiện các lệnh bị từ chối trong tab log. |
| Chi phí chạy vòng | Giới hạn số lượt gọi, vòng review, thời gian; hiện token/chi phí trực tiếp. |
| Worktree tốn đĩa (`node_modules`, `target/`) | Lệnh chuẩn bị tùy dự án; ô task được dùng lại nên số ô xấp xỉ số task chạy song song (task lỗi / bỏ qua vẫn giữ ô của nó); nút Dọn worktree cho lượt đã kết thúc; tùy chọn dùng chung `CARGO_TARGET_DIR`. |
| Leader trả JSON sai | Schema bắt buộc + kiểm tra + 1 lần nhắc lại. |
| Agent đọc bí mật trong repo (`.env`) | Cảnh báo ở lượt chạy đầu nếu thấy tệp bí mật không bị `.gitignore`; worktree chỉ chứa tệp đã commit. |
| Repo đang có thay đổi chưa commit | Bắt đầu lượt chạy đòi cây làm việc sạch (hoặc tạo nhánh tích hợp từ commit hiện tại và cảnh báo phần chưa commit không được dùng). |

#### 7b. Trạng thái triển khai (giai đoạn 1 — đã xong)
* **Backend** (`src-tauri/src/agents/`):
  * `adapter.rs`: dựng lệnh headless và đọc stream-json cho `claude`, `codex`, `agy`, `cursor-agent`. Đã kiểm với CLI thật: claude/codex/agy trả JSON đúng schema (`claude --json-schema`, `codex exec --output-schema`, `agy --json-schema`); cursor nhét schema vào prompt.
  * `process.rs`: chạy CLI trong process group riêng (dừng/hết giờ giết cả con cháu), stderr hiện mờ trong log, stdout thô lưu `<data_dir>/agents/runs/<run>/<invocation>.jsonl`.
  * `git.rs`: worktree, commit (dùng danh tính git của người dùng, thiếu thì dùng `Command Manager Agents`), diff ba chấm so với nhánh tích hợp, merge `--no-ff` (xung đột → abort, trả danh sách tệp), glob scope.
  * `engine.rs`: máy trạng thái; task chạy **tuần tự** theo phụ thuộc. Lệnh kiểm tra thất bại thì review luôn bị đổi thành "Cần sửa". Worker không đổi tệp nào → task lỗi (gợi ý số thao tác bị từ chối quyền).
  * Migration 016: `agent_project`, `agent_cli_profile`, `agent_run`, `agent_task`, `agent_invocation`. Mở app: lượt chạy đang "running" thành "Tạm dừng".
* **Terminal theo agent** (`views/agents/AgentLanes.vue`): khung "Hoạt động agent" mặc định là lưới, mỗi agent một terminal (Leader: thiết kế, kế hoạch, review; mỗi task: worker của nó), tự theo lượt gọi mới nhất, chọn lại lượt cũ, phóng to, mở thành tab Workspace. Nút "Danh sách" trả về danh sách lượt gọi theo thời gian (lựa chọn nhớ trong máy).
* **Tab log:** mỗi lượt gọi là một terminal chỉ-đọc (`agent:<id>`, shell kind `agent`) trong process manager; nút dừng của tab dừng agent. Tab cũ (sau khi khởi động lại app) được dựng lại từ tệp jsonl.
* **Nhiều repo** (migration 017: cột `repos` ở `agent_project`, `agent_run`, `agent_task`; dữ liệu cũ đọc như một repo `.`): `agents/workspace.rs` dò repo và quy ước đường dẫn.
* **UI:** SCR-09, MOD-21/22/23, "Đội & CLI" (`AgentTeamModal`: model, effort, tham số thêm, tự duyệt; thiết lập dự án), xem diff (`AgentDiffModal`). Vào màn hình từ thanh điều hướng hoặc chuột phải thư mục local trong Files pane → "Mở Agent Studio tại đây".
* **Thao tác task** (chỉ khi lượt chạy không chạy, ở bước triển khai): Thử lại (xung đột merge: app merge nhánh tích hợp vào nhánh task rồi giao worker gỡ xung đột), Giao lại cho CLI khác, Bỏ qua review (merge luôn), Bỏ qua task, Yêu cầu agent sửa lại (góp ý của người dùng thành một vòng review).
* **Tiết kiệm token / hạn mức** (sau lượt chạy thật đầu tiên: một bước thiết kế sinh 3 agent Explore, ~24M token, ~40% hạn mức 5 giờ):
  * Claude chạy với `--disallowedTools Agent Task Workflow Monitor …` (không sinh agent con, không việc nền) và `--max-budget-usd` = phần ngân sách còn lại.
  * `Limits`: ngân sách USD (mặc định $5), ngưỡng hạn mức % (mặc định 85; 0 = tắt), tự chạy tiếp khi reset. App đọc `rate_limit_event` của Claude (cửa sổ 5 giờ / 7 ngày): chạm ngưỡng thì dừng agent, lượt chạy "Tạm dừng" và tự chạy tiếp lúc reset (+1 phút). CLI báo hết hạn mức ("session limit", "usage limit") cũng là tạm dừng, không phải lỗi.
  * Lượt gọi bị ngắt (dừng, hết giờ, hết hạn mức, đóng app) được đánh dấu `resumable` (migration 018); lần sau bước đó tiếp tục phiên cũ (`--resume`, prompt "làm tiếp") thay vì làm lại từ đầu.
  * Model / effort theo bước trong "Đội & CLI" (migration 018: `step_models`): thiết kế & kế hoạch / viết code & sửa / review. Mặc định của claude: viết code Sonnet, review Sonnet effort low; leader giữ model mặc định của tài khoản.
  * Lệnh kiểm tra thất bại → trả thẳng cho worker sửa, không gọi reviewer.
  * `agents/context.rs`: bước thiết kế nhận bản đồ repo (thư mục + số tệp từ `git ls-files`, tệp hướng dẫn AGENTS.md/CLAUDE.md); PR GitHub trong yêu cầu được tải một lần bằng `gh` vào `<run>/context/` (mô tả + diff). Worker claude/codex đọc thiết kế từ `context/design.md` thay vì mang cả bản thiết kế trong prompt; claude được `--add-dir` thư mục này.
  * Prompt dặn đọc có chủ đích; reviewer xét từ diff.
* **Ghi chú bàn giao:** mỗi lượt worker kết thúc bằng ghi chú cho đồng đội (đã đổi gì, quyết định, helper nên dùng lại); app lưu cùng danh sách tệp đã đổi (`agent_task.handoff`, migration 019) và đưa ghi chú của các task đã merge cùng repo vào prompt task sau. Task vẫn là phiên mới; ghi chú thay cho việc thừa kế cả hội thoại.
* **Làm tiếp lượt chạy đã kết thúc** (đã merge hoặc giữ nhánh): nút "Làm tiếp" (`FollowUpModal`) nhận yêu cầu mới, ví dụ comment review trên PR. Leader lập kế hoạch tiếp trong phiên cũ, kèm thiết kế, contract và ghi chú của các task đã làm; link PR trong yêu cầu được tải lại cùng review, comment theo dòng (`gh api .../pulls/N/comments`) và hội thoại. Task mới thuộc `batch` n (hiện nhãn "tiếp #n"); Cổng 1 chỉ sửa task của batch hiện tại; contract được nối thêm "## Follow-up n". Đã merge: nhánh tích hợp đặt lại từ nhánh gốc hiện tại; giữ nhánh: làm tiếp trên nhánh đó.
* **Model theo lượt chạy:** MOD-21 chọn model / effort cho leader (thiết kế & kế hoạch) và cho từng vai; "Giao lại" chọn CLI + model cho một task. Thứ tự ưu tiên: task → vai / leader của lượt chạy → model theo bước của profile → model của profile. Review dùng model Review của profile. Khi lượt chạy không chạy (tạm dừng, lỗi, chờ, ở cổng, đã xong), nút "Model" (`RunModelsModal`) sửa model / effort của leader và từng vai; áp dụng từ bước sau, vai và CLI giữ nguyên.
* **Rule & skill của dự án** (`agents/guides.rs`): quét thư mục dự án và từng repo — rule `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `.claude|.cursor|.agent(s)/rules/*`; skill `<.claude|.agents|.agent|.codex|.cursor|.gemini>/skills/*/SKILL.md` (tên + mô tả từ front matter; cùng skill cho nhiều CLI hoặc bản ở thư mục gốc trùng tên với skill của repo chỉ liệt kê một lần). Mọi prompt (leader, worker, reviewer) có đoạn rule & skill của các repo liên quan: đường dẫn theo workspace của agent, tệp không có trong workspace (skill ở thư mục gốc không thuộc repo) dùng đường dẫn tuyệt đối và claude được `--add-dir`. Leader nêu skill cần theo trong mô tả task; worker theo skill khớp task (bỏ bước commit/push/PR); reviewer review theo skill review của repo, không chạy lại lệnh kiểm tra.
* **Đề xuất lệnh kiểm tra:** kế hoạch có thêm `checks` (repo, setup, commands) cho repo chưa có lệnh kiểm tra, lấy từ rule/skill/CI. App lưu ở `agent_run.suggested_checks`; Cổng 1 có tab "Lệnh kiểm tra" để sửa / bỏ chọn; chỉ khi duyệt mới lưu vào thiết lập dự án (lệnh do AI đề xuất không tự chạy khi chưa có người duyệt).
* **Timeout theo dự án / lượt chạy / task:** giới hạn của lượt chạy được nhớ làm mặc định của dự án (`agent_project.limits`) cho lượt sau; nút "Thiết lập" (`RunModelsModal`) sửa timeout, ngân sách, ngưỡng hạn mức, số vòng, số lượt gọi bất cứ lúc nào (agent đang chạy giữ timeout lúc bắt đầu) và model khi lượt chạy dừng. Task nặng có timeout riêng (`agent_task.timeout_minutes`, ô "Timeout" trong Task Inspector hoặc khi giao lại hàng loạt) cho bước viết code/sửa. Mỗi repo có "Timeout mỗi lệnh chuẩn bị / kiểm tra" (mặc định 15 phút). Tối đa 600 phút. Hết giờ: lượt gọi được đánh dấu chạy tiếp được, "Thử lại" làm tiếp trong phiên cũ.
* **Gợi ý model từ CLI** (`agents/models.rs`, lệnh `agents_models`): `agy models` (`id<TAB>tên`), `cursor-agent models` (`id - tên`), `codex debug models` (JSON, model có `visibility: "list"`, theo `priority`); claude không có lệnh liệt kê nên dùng alias `opus/sonnet/haiku`. Danh sách đọc một lần rồi giữ trong bộ nhớ; "Đội & CLI" có nút đọc lại cho từng CLI. Mọi ô model (Đội & CLI, tạo lượt chạy, Thiết lập, Giao lại, giao lại hàng loạt) gợi ý theo danh sách này (`useAgentModels`); vẫn gõ được tên khác.
* **Worker chạy được lệnh, nhưng không push:** claude ở bước viết code được `--allowedTools Bash` (acceptEdits chỉ tự duyệt sửa tệp, lệnh nào cũng bị từ chối khi chạy headless) và các luật `Bash(git push:*)`, `Bash(git commit:*)`, `Bash(gh pr create:*)`… (chỉ là lớp mỏng: luật so khớp đầu lệnh, `git -C x push` lọt qua). Chặn thật nằm ở môi trường tiến trình mọi CLI khi ghi: `GIT_CONFIG_*` đặt `url.command-manager-blocked-push://.pushInsteadOf=` (tiền tố rỗng → mọi push hỏng, fetch không ảnh hưởng), `gh` có thư mục cấu hình rỗng và không token. Leader không lập task commit/push/PR.
* **Push & tạo PR ở Cổng 2** (`OpenPrModal`, `agents_pr_draft`, `agents_run_open_prs`, migration 021 `agent_run.pull_requests`): chọn repo có thay đổi, tên nhánh push (mặc định nhánh tích hợp, hoặc nhánh của PR trước), nhánh đích, tiêu đề, mô tả (soạn sẵn từ yêu cầu, task, ghi chú bàn giao, kết quả kiểm tra — không tốn token), draft. App chạy `git push origin <tích hợp>:<nhánh>` (hook pre-push vẫn chạy, tối đa 60 phút) rồi `gh pr create`; nhánh đã có PR thì chỉ push để cập nhật. Lượt chạy thành "Giữ nhánh", link PR hiện ở đầu lượt chạy; "Làm tiếp" theo review rồi push lại cập nhật đúng PR đó.
* **Commit message theo quy ước của repo**: app vẫn là người commit, nhưng worker đặt message — cuối câu trả lời có khối `<commit>…</commit>`. Prompt đưa quy ước của repo: rules / AGENTS.md / skills (ưu tiên), cấu hình commitlint (`commitlint.config.*`, `.commitlintrc*`, `package.json#commitlint`), 15 subject gần nhất của nhánh gốc (`origin/<base>`, bỏ các commit `cm(...)` của app); ngôn ngữ theo codebase; không ghi mã task / vòng. Repo có hook `commit-msg` (commitlint) thì app chạy thử hook với message đó (PATH có nvm / volta); bị từ chối → hỏi lại worker một lần trong cùng phiên (bước `commit`, chỉ đọc) kèm output của hook. Không có khối `<commit>` → message cũ `cm(<task>): <tiêu đề>`. Leader tự sửa lỗi push cũng đặt message như vậy; Push bằng AI được dặn commit theo quy ước repo. Task merge vào nhánh tích hợp thành **một commit** (squash), mang message đầu tiên worker đặt.
* **Worker không chạy lại lệnh kiểm tra của app, CLI xong là dừng**: prompt triển khai liệt kê lệnh kiểm tra của các repo trong task (vd `pnpm typecheck`, `pnpm lint`…) và dặn worker không tự chạy chúng hay cả bộ lint/test — app chạy ngay sau lượt; worker chỉ chạy test của tệp đã sửa, mọi lệnh ở foreground (không chạy nền rồi `sleep`/`pgrep`/schedule để chờ, không watcher/dev server). Khi CLI đã gửi kết quả cuối (`result`) mà 15 giây sau chưa thoát (lệnh chạy nền giữ stdout — agy chờ chúng) thì app dừng cả process group và nhận kết quả như thành công, thay vì chờ đến timeout.
* **Xung đột rebase khi push → leader tự giải**: rebase lên `origin/<base>` trước khi push bị xung đột thì lỗi push được đánh dấu `conflict`; "Leader xử lý lỗi push" không phân loại / giao task nữa (task giải xung đột bằng commit merge, mà lần push sau rebase làm phẳng mất nên xung đột quay lại). App bắt đầu rebase trong worktree tích hợp và dừng ở từng commit xung đột; leader (một phiên, quyền ghi) sửa các tệp xung đột — giữ thay đổi của base, đưa ý của commit lên trên, không chạy git / test; app kiểm tra không còn marker, `git add` + `rebase --continue` (commit thành rỗng thì `--skip`), tối đa 40 lần dừng; xong thì push lại (hook pre-push chạy kiểm tra). Còn marker / leader lỗi → trả nhánh tích hợp về như trước. Prompt phân loại lỗi push cũng ưu tiên `self` (leader tự sửa) cho mọi chỗ sửa làm được trong một lần, `tasks` chỉ cho việc lớn.
* **agy: token đếm đúng, output ngắn, tự dừng đúng hạn**: token của một lượt agy = cộng usage của từng lần gọi model trong lượt (`step_update` agent_response) — `result.usage` của agy là tổng cả cuộc hội thoại nên lượt tiếp tục phiên (`--conversation`) từng bị đếm cả các lượt trước (vòng sửa báo gấp 2–5 lần thật). Prompt worker (triển khai / sửa) dặn giữ output lệnh ngắn: reporter gọn (`vitest run --reporter=dot`…), `| tail -n 60`, đọc tệp một lần thay vì nhiều đoạn nhỏ, gộp tìm kiếm, không in cả diff / log. agy nhận `--print-timeout` = timeout của bước trừ 1 phút để tự kết thúc lượt trước khi app phải dừng nó.
* **agy: lỗi cũ của hội thoại không làm hỏng lượt đã xong**: `result` của agy giữ status / error của cả hội thoại — lượt tiếp tục sau một lượt hết quota vẫn kết thúc `ERROR … quota reached` dù đã làm xong và trả lời đầy đủ. Lượt nào đã có câu trả lời và không có bước `error_message` của chính nó thì lỗi đó được bỏ qua (ghi một dòng vào log), app commit và đi tiếp như thường.
* **Mỗi task một commit trên nhánh tích hợp**: task được merge vào nhánh tích hợp bằng `git merge --squash` + một commit (`--no-verify`), không còn commit merge `cm: merge …` và các commit từng vòng sửa / sửa tay. Message là message đầu tiên worker đặt trong nhánh task (bỏ các `cm(...)` / `cm:` của app); không có thì `cm(<task>): <tiêu đề>`. Nhánh tích hợp thẳng (không commit merge) nên push chỉ rebase khi base đi tiếp, và mỗi task chỉ là một chỗ có thể dừng khi rebase. Xung đột khi squash: worktree tích hợp được trả lại (`reset --merge`), task sang "Xung đột" như trước. Gộp vào nhánh gốc ở Cổng 2 vẫn là merge `--no-ff`.
* **Nút "Gộp commit"** (thanh lượt chạy, ở Cổng 2 hoặc khi đã "Giữ nhánh", lúc không chạy): modal liệt kê commit của nhánh tích hợp so với nhánh gốc (merge-base với `origin/<base>` — base của PR nếu có — hoặc base lúc bắt đầu), theo từng repo, và đề xuất message (tiêu đề PR đã viết, hoặc tiêu đề lượt chạy, kèm danh sách subject của worker); sửa được trước khi gộp. Gộp = `reset --soft` về điểm đó + một commit `--no-verify`, chỉ repo có từ 2 commit; worktree phải sạch, không rebase dở; kiểm tra cây code không đổi, đổi thì hoàn tác. PR đã push: lần push tới thấy nhánh trên origin không còn nằm trong lịch sử nên push `--force-with-lease` (chỉ ghi đè đúng commit đã thấy).
* **Ngôn ngữ trong code** (`prompts::CODE_LANGUAGE`): yêu cầu viết tiếng Việt nhưng mọi thứ ghi vào repo (comment, docstring, tên, tên test, message cho dev, docs) theo ngôn ngữ codebase đang dùng — xem comment quanh chỗ sửa; chuỗi hiển thị cho người dùng theo file i18n; chỉ phần trả lời (tóm tắt, ghi chú bàn giao) theo ngôn ngữ yêu cầu. Có trong prompt triển khai, sửa (cả giải quyết xung đột), leader tự sửa lỗi push, Push bằng AI; contract trong thiết kế viết tên / kiểu / chữ ký theo codebase; reviewer coi comment / tên / message sai ngôn ngữ là `must`.
* **Tìm hiểu + Cổng 0 — QA** (migration 024 `agent_run.research`; `agents_research_answer`, `agents_research_again`; `QaGateModal`): tùy chọn "Tìm hiểu trước" khi tạo lượt (nhớ theo thư mục dự án). Trước Thiết kế, leader (chỉ đọc; được chạy lệnh chỉ đọc: git log/show, gh pr/issue view, curl GET tới dịch vụ chạy local) quét theo rules / skills của dự án xem có gì chặn: phụ thuộc chưa có (API, PR chưa merge, migration), spec thiếu / mâu thuẫn (docs vs code vs hệ thống chạy), quyết định chỉ người làm được, môi trường. Báo cáo: tóm tắt, danh sách đã kiểm tra (sẵn sàng / thiếu / chưa rõ, kèm nguồn), QA (id, mức `blocker` / `question`, chi tiết, câu hỏi, giả định, nguồn). Có QA `blocker` → dừng ở **Cổng 0**: mỗi QA một ô trả lời (nút "Dùng giả định của leader"); câu chặn bắt buộc trả lời; "Tìm hiểu lại" kèm ghi chú (leader làm lại trong cùng phiên, biết các câu trả lời đã có). Không có câu chặn → đi thẳng vào Thiết kế với giả định của leader. Thiết kế chạy tiếp trong phiên của bước tìm hiểu, nhận QA + câu trả lời (câu trả lời thắng giả định); PR soạn sẵn có mục "QA". Nút "Báo cáo tìm hiểu" xem lại sau đó.
* **Một phiên leader cho cả lượt chạy** (migration 024 `agent_run.leader_chat`; `agents_leader_chat`; `LeaderChatPanel`): tìm hiểu, thiết kế, kế hoạch, làm tiếp, chuẩn bị test / hỏi đáp khi test / xác nhận lỗi, xem lỗi push, Verify PR, viết PR bằng AI đều resume **cùng** `leader_session`, nên leader nhớ suốt lượt chạy. Claude giữ phiên theo thư mục chạy, nên mọi lượt của leader chạy ở thư mục dự án (chỉ đọc); code nó cần xem (worktree tích hợp, `_verify`) được cấp bằng `--add-dir` và prompt chỉ rõ đường dẫn. Mỗi lượt chạy có khóa: một lượt leader một lúc (chat trong lúc leader đang thiết kế thì chờ). Phiên mất (dữ liệu CLI bị xoá) → lượt đó tự mở phiên mới. Không dùng chung: review từng task (chạy song song, phiên riêng), Push bằng AI và bước leader tự sửa lỗi push (ghi trong worktree tích hợp — phiên riêng ở đó, nhận chẩn đoán của leader). **Chat với leader**: ngăn bên phải, hỏi lúc nào cũng được (chỉ đọc, model của bước Review), lịch sử lưu theo lượt chạy.
* **Leader xử lý lỗi push** (`agents_run_fix_push`, `agents_push_failure_dismiss`, `<run>/push-failure.json`, không cần migration): push / tạo PR thất bại (hook pre-push, rebase xung đột…) thì app lưu lỗi, phần cuối output đã bỏ mã màu (24 KB) và yêu cầu push; lượt chạy hiện khung "Push lỗi" (output xem được, ô ghi chú, nút *Leader xử lý lỗi push* / *Bỏ qua*), modal Push & tạo PR cũng có nút đó khi push lỗi. Leader (chỉ đọc, bước `triage`) đọc output + code và chọn `retry` (flaky / môi trường → push lại ngay), `self` (lỗi nhỏ: leader sửa tiếp trong cùng phiên với quyền ghi ở worktree tích hợp, app commit `cm(push-fix)` rồi push lại), `tasks` (thêm task sửa, lượt chạy quay về triển khai; merge xong và kiểm tra tích hợp qua thì tự push lại đúng yêu cầu cũ) hoặc `none` (giải thích để người quyết định). Push lại vẫn lỗi thì lỗi mới thay lỗi cũ, bấm lại để leader xem tiếp; push thành công thì xóa lỗi.
* **Viết PR bằng AI** (`agents_pr_ai_draft`, bước `describe` dùng model Review của leader, chỉ đọc, trong worktree tích hợp): nút trong modal Push & tạo PR, kèm ô gợi ý (mã ticket…). Prompt gồm rules / skills của dự án (giới hạn ở repo đã chọn), template PR của repo (`.github/pull_request_template.md`, `PULL_REQUEST_TEMPLATE.md`, `docs/…`), commit và danh sách tệp của lượt chạy, 15 commit gần nhất của nhánh đích (để theo quy ước tiêu đề), ghi chú bàn giao, kết quả kiểm tra. Thứ tự ưu tiên: rules / skills → template → kiểu commit của nhánh đích; không bịa ticket, link, kết quả test. Kết quả điền vào tiêu đề / mô tả, có nút Hoàn tác.
* **Chống lặp review ↔ sửa:** trước mỗi vòng sửa app ghi HEAD của từng repo trong worktree; vòng sửa không để lại commit / thay đổi nào thì không review lại mà chuyển task sang "Cần người xem" kèm câu trả lời của agent (worker không đồng ý với review hoặc không làm được). Chốt này không phụ thuộc giới hạn số vòng. Chi phí / token của phiên Claude được tiếp tục chỉ tính phần tăng thêm (Claude báo cộng dồn cả phiên); `--max-budget-usd` cộng phần đã tiêu của phiên.
* **Gắn PR tạo tay** (`AttachPrModal`, `agents_run_attach_pr`): ở Cổng 2 hoặc khi lượt chạy đã kết thúc, dán link PR (nhánh / nhánh đích đọc bằng `gh pr view`, hoặc nhập tay). Ở Cổng 2 lượt chạy kết thúc "Giữ nhánh". Khi "Làm tiếp", repo có PR đi tiếp từ đầu nhánh PR mới nhất (`git fetch origin <nhánh>`, rồi nhánh tích hợp đặt lại tại đó) và comment review của mọi PR đã gắn được tải lại; push ở Cổng 2 cập nhật đúng PR.
* **Verify PR** (nút cạnh link PR khi lượt chạy đã kết thúc, `agents_run_verify_prs`, kết quả ở `<run>/verification.json`): với mỗi PR đã gắn / đã tạo — đọc trên GitHub bằng `gh` tệp thay đổi, trạng thái, review decision, và các thread review chưa resolve mà comment cuối không phải của tác giả PR (GraphQL `reviewThreads`) cùng review CHANGES_REQUESTED mới nhất; so tệp PR với tệp lượt chạy đã làm (diff nhánh tích hợp + ghi chú bàn giao) — dưới một nửa là "có thể gắn nhầm"; leader (model Review) review cả PR trên worktree tạm tại `origin/<nhánh>` với diff so với nhánh đích, đánh `must` thay đổi không thuộc yêu cầu. Còn comment mở hoặc lỗi `must` (và PR không nghi gắn nhầm) → tự "Làm tiếp" với nội dung đó.
* **Terminal của kiểm tra / chuẩn bị:** log lệnh chuẩn bị và kiểm tra của task, kiểm tra tích hợp, tải ngữ cảnh, push & PR (`SideLog`, giữ trong bộ nhớ phiên, `RunDetail.side_logs`) hiện trong lưới terminal cùng các lượt gọi: của task ở ô task, còn lại ở ô Leader; Task Inspector có "Xem kiểm tra" / "Xem reviewer" theo trạng thái task.
* **Làm tiếp → push lên PR hiện tại:** "Làm tiếp" có ô "Xong thì tự push lên PR hiện tại" (mặc định bật khi lượt chạy có PR, lưu ở `FollowUp.push_pr`): khi mọi task merge và kiểm tra tích hợp qua, app push lên nhánh các PR đã có (không mở PR mới) và kết thúc lượt chạy; kiểm tra lỗi / push lỗi thì dừng ở Cổng 2 kèm lý do. Ở Cổng 2, lượt chạy có PR có nút chính "Push lên PR hiện tại".
* **Push lên PR cho lượt chạy đã kết thúc** (`agents_pr_pending`, `agents_run_push_prs`): lượt chạy "Giữ nhánh" / "Đã merge" có PR hiện nút "Push lên PR (N commit)" — N = commit của nhánh tích hợp mà bản `origin/<nhánh PR>` app biết gần nhất còn thiếu (ẩn khi 0). Có xác nhận; push fast-forward lên nhánh các PR đã có (hook pre-push chạy, không force, không mở PR mới); trạng thái lượt chạy giữ nguyên.
* **Rebase trước khi push:** repo có hook từ chối nhánh chậm so với nhánh đích hoặc có commit merge (nhánh tích hợp gộp task bằng `--no-ff`). Khi push (Cổng 2, tự push khi làm tiếp, "Push lên PR"), app fetch `origin/<nhánh đích>` và `origin/<nhánh PR>`; nhánh cần rebase thì rebase trong worktree tạm `_push` (làm phẳng merge; xung đột → `rebase --abort`, báo tệp, không push), push bằng `--force-with-lease=refs/heads/<nhánh>:<commit vừa fetch>`, rồi đặt nhánh tích hợp tại commit đã push. Nút đổi thành "Rebase & push lên PR" với xác nhận nêu rõ lịch sử nhánh PR được viết lại. Lỗi push hiện các dòng `pre-push:` của hook.
* **Push bằng AI** (`AiPushModal`, `agents_run_ai_push`, bước `push`, quyền `Access::Push`): ở Cổng 2 hoặc khi lượt chạy đã kết thúc và có PR — chọn CLI / model / effort / ghi chú; agent làm trong worktree `_ai-push` trên nhánh tạm `cm/<run>/ai-push` (từ nhánh tích hợp): fetch, rebase lên nhánh đích, gỡ xung đột, chạy kiểm tra + sửa, `git push --force-with-lease origin HEAD:<nhánh PR>` (không `--no-verify`), theo skill push của dự án. Quyền Push: claude chạy Bash không luật chặn git; codex `workspace-write` + mạng + `--add-dir <git dir chung>`; agy bỏ `--sandbox`; cursor `--sandbox disabled`; không áp môi trường chặn push. Chạy nền như một driver (Dừng ngay được), log ở ô Leader; chỉ tính xong khi `origin/<nhánh PR>` đúng bằng HEAD agent làm ra, rồi nhánh tích hợp đặt lại tại đó.
* **Task test thủ công (người làm)** (migration 022: `agent_task.kind`, `agent_task.human`; trạng thái `awaiting_human` "Chờ người test", `triage` "Leader xác nhận lỗi", `passed` "Đã test ✓" — tính là đã xong): thêm tay ở Cổng 1 ("Thêm task test thủ công": mô tả cho AI — cần test gì, AI phải đưa ra gì — và các task cần test, mặc định mọi task agent). Đến lượt: AI (model Review, chỉ đọc, trên nhánh tích hợp) đọc mô tả + ghi chú bàn giao + code, đưa output (`TestGuide`: tóm tắt, chuẩn bị, case có bước + kết quả mong đợi); lượt chạy chạy tiếp task khác rồi dừng "Chờ người test". Người test (`HumanTestPanel` trong Inspector): đánh Đạt/Lỗi từng case + ghi chú, nhận xét chung, ảnh (dán Ctrl+V hoặc chọn tệp; lưu ở `<run>/context/human/<key>/`), "Tạo lại hướng dẫn", ô **hỏi leader** (một phiên cho mỗi task). Đạt → `passed`. Không đạt → leader (model Lead) đọc kết quả, ảnh, cuộc hỏi đáp, xác nhận lỗi và lập task sửa (key mới, mô tả kèm đường dẫn ảnh); task test phụ thuộc các task sửa, sửa xong AI chuẩn bị vòng mới tập trung vào phần lỗi/đã sửa. Leader không thấy lỗi → trả lời trong ô hỏi đáp, task về "Chờ người test".
* **Review lại** (Task Inspector, `agents_task_rereview`): leader review lại code hiện tại trong worktree của task — phần người dùng sửa tay được commit trước, lệnh kiểm tra chạy lại — kể cả khi task đang lỗi / cần người xem. Đạt: merge; chưa đạt: nhận xét mới, vòng sửa còn lại tính như thường.
* **Giao lại hàng loạt:** khi có task lỗi / cần người xem và lượt chạy không chạy, đầu bảng task có nút "Giao lại N task lỗi" (`BulkReassignModal`): chọn task, CLI, model, effort một lần; mỗi task mở phiên mới trên cùng worktree, rồi lượt chạy làm lần lượt. Giao lại cùng CLI với model khác được phép.
* **Hết hạn mức của CLI khác:** lỗi kiểu "Individual quota reached … Resets in 149h8m18s" (agy) được nhận là hết hạn mức: lượt chạy tạm dừng (không đánh lỗi task) và tự chạy tiếp sau thời gian reset đọc được trong thông báo.

#### 8. Lộ trình Triển khai
| Giai đoạn | Nội dung |
|---|---|
| **1. Lõi** | Adapter `claude`, `codex`, `agy`, `cursor-agent`; phát hiện CLI; một lượt chạy, task **tuần tự**; 2 cổng duyệt; vòng review → sửa; worktree + commit + merge; tab xem trực tiếp; tạm dừng/tiếp tục. |
| **2. Song song** | Lập lịch theo phụ thuộc, nhiều agent cùng lúc, xung đột scope, xung đột merge, lệnh kiểm tra + bước tích hợp, giới hạn & chi phí. |
| **3. Mở rộng** | `gemini` + adapter tùy biến (mẫu argv), đội mẫu, chạy lại một task với agent khác để so sánh, xuất báo cáo lượt chạy. |
| **4. (Tùy chọn)** | Chế độ "leader tự điều phối": app cung cấp MCP server (`create_task`, `assign`, `get_diff`, `send_feedback`, `approve`) để một phiên leader tương tác tự quản lý đội. |

---

## 4. Thiết kế Chi tiết Các Hộp Thoại & Hộp Cảnh Báo (Modals & Dialogs)

---

### MOD-02: Modal Thêm / Chỉnh Sửa Lệnh (Command Definition Editor)

* **Tiêu đề:** *"Tạo Câu Lệnh Mới"* hoặc *"Chỉnh Sửa Câu Lệnh: [Tên]"*
* **Kích thước:** 640px x 580px (Modal trung tâm có backdrop làm mờ).
* **Wireframe:**

```
+-----------------------------------------------------------------------------+
|  ⚡ Chỉnh Sửa Câu Lệnh                                                 [X]  |
+-----------------------------------------------------------------------------+
|  Tên gợi nhớ của lệnh (*)                                                   |
|  [ Vite Frontend Dev Server                                            ]    |
|                                                                             |
|  Phương thức thực thi (*)                                                   |
|  ( ) Chạy trực tiếp qua mảng đối số (Direct Argv) - Khuyến nghị an toàn     |
|      Chạy thẳng binary, không qua shell trung gian, tránh escape lỗi ký tự. |
|  (o) Chạy qua vỏ lệnh (Shell Execution: bash / sh / zsh / cmd)              |
|      Dùng khi lệnh cần nối ống (pipe |), xuất file (>), hoặc biến môi trường|
|                                                                             |
|  Chuỗi dòng lệnh (Execution String) (*)                                     |
|  +-----------------------------------------------------------------------+  |
|  | pnpm --filter web run dev --host 0.0.0.0 --port 3000                  |  |
|  |                                                                       |  |
|  +-----------------------------------------------------------------------+  |
|  [⚡ Kiểm tra cú pháp nhanh]               Môi trường giả lập: Shell Default |
|                                                                             |
|  Thư mục làm việc (Working Directory - Tùy chọn)                            |
|  [ /data/Second/htdocs/projects/command-manager                      ] [Duyệt]|
|                                                                             |
|  Gán vào Nhóm lệnh                                                          |
|  [x] Web Platform Development    [ ] Infrastructure    [ ] Microservices     |
|                                                                             |
|  ⚡ Quick Access                                                   [●━]      |
|  Hiện trong mục Quick Access ở màn Terminal để dán hoặc chạy nhanh           |
|  vào terminal đang focus.                                                   |
+-----------------------------------------------------------------------------+
|  [Hủy Bỏ]                                          [💾 Lưu Định Nghĩa Lệnh]  |
+-----------------------------------------------------------------------------+
```

* **Ràng buộc & Validate:**
  * `name`: Bắt buộc, độ dài từ 2 đến 100 ký tự, không chứa ký tự điều khiển.
  * `execution_string`: Bắt buộc, không được để trống.
  * `is_shell`: Radio button rõ ràng. Nếu người dùng chọn Shell, hiển thị cảnh báo nhỏ: *"Lưu ý: Lệnh chạy trong Shell có thể chịu ảnh hưởng bởi biến môi trường của hệ thống host"*.
  * `quick_access`: Switch toggle "⚡ Quick Access". Mặc định tắt (`false`) khi tạo mới lệnh. Khi nhân bản lệnh (Duplicate `[⧉]`), giữ nguyên giá trị của lệnh gốc. Giá trị được lưu đồng bộ cùng form qua IPC `commands_create` / `commands_update`.

---

### MOD-04: Modal Soạn Nhóm Lệnh & Thứ Tự Thực Thi (Group Composer)

* **Tiêu đề:** *"Cấu Hình Nhóm Lệnh & Trình Tự Thực Thi (Workflow Sequencer)"*
* **Wireframe:**

```
+-----------------------------------------------------------------------------+
|  📁 Cấu Hình Nhóm Lệnh: Web Platform Development                       [X]  |
+-----------------------------------------------------------------------------+
|  Tên nhóm: [ Web Platform Development                                  ]    |
|                                                                             |
|  [x] Tự động khởi động nhóm này khi mở ứng dụng (Autostart)                 |
|      Nhóm sẽ được Process Manager khởi chạy ngay sau khi giữ Single-Instance|
|                                                                             |
|  Danh sách lệnh thực thi tuần tự (Kéo thả ⠿ để đổi execution_order):       |
|  +-----------------------------------------------------------------------+  |
|  | ⠿ 1. [Argv] docker-postgres-init       (Thứ tự: 1)             [X Gỡ] |  |
|  | ⠿ 2. [Shell] pnpm prisma db push       (Thứ tự: 2)             [X Gỡ] |  |
|  | ⠿ 3. [Shell] nestjs-backend-dev        (Thứ tự: 3)             [X Gỡ] |  |
|  | ⠿ 4. [Shell] vite-frontend-dev         (Thứ tự: 4)             [X Gỡ] |  |
|  +-----------------------------------------------------------------------+  |
|  [+ Thêm lệnh từ Thư Viện vào nhóm này]                                      |
|                                                                             |
|  Chính sách khi có lệnh gặp lỗi (Exit code != 0):                           |
|  (o) Dừng toàn bộ các lệnh tiếp theo trong nhóm                             |
|  ( ) Vẫn tiếp tục thực thi các lệnh phía sau                                |
+-----------------------------------------------------------------------------+
|  [Hủy]                                                 [💾 Lưu Cấu Hình Nhóm]|
+-----------------------------------------------------------------------------+
```

---

### MOD-08: Hộp Thoại Wizard Khôi Phục Dữ Liệu & Bảo Vệ Rollback (Restore Wizard)

* **Tiêu đề:** *"Quy Trình Khôi Phục Cơ Sở Dữ Liệu SQLite"*
* **Wireframe:**

```
+-----------------------------------------------------------------------------+
|  ⚠️ CẢNH BÁO TÁC VỤ ĐẶC QUYỀN: KHÔI PHỤC CƠ SỞ DỮ LIỆU                 [X]  |
+-----------------------------------------------------------------------------+
|  Tệp nguồn: /home/emil/Downloads/backup_remote_2026.sqlite                   |
|                                                                             |
|  KẾT QUẢ KIỂM TRA TÍNH TOÀN VẸN (PRE-FLIGHT CHECK):                         |
|  [✔] Cấu trúc SQLite: Hợp lệ (PRAGMA integrity_check: ok)                   |
|  [✔] Phiên bản lược đồ (Schema Version): Tương thích v1.0.0                 |
|  [✔] Tổng số lượng: 12 commands, 3 groups, 42 history records               |
|                                                                             |
|  QUY TRÌNH AN TOÀN ĐƯỢC THỰC HIỆN TỰ ĐỘNG:                                  |
|  1. Hệ thống sẽ tạo bản backup dự phòng: app.db.bak_{timestamp}             |
|  2. Toàn bộ 2 tiến trình đang chạy ngầm sẽ được dừng an toàn (SIGTERM).     |
|  3. Kết nối SQLite hiện tại sẽ đóng lại; xóa file WAL/SHM tạm thời.         |
|  4. Thay thế file DB và mở lại kết nối.                                     |
|  5. NẾU CÓ LỖI: Tự động khôi phục hoàn nguyên file backup dự phòng.         |
|                                                                             |
|  [ ] TÔI XÁC NHẬN RẰNG TỆP BACKUP NÀY ĐẾN TỪ NGUỒN TIN CẬY VÀ ĐỒNG Ý GHI ĐÈ |
+-----------------------------------------------------------------------------+
|  [Hủy Bỏ Thao Tác]                     [🔒 BẮT ĐẦU KHÔI PHỤC VÀ TẢI LẠI APP] |
+-----------------------------------------------------------------------------+
```

---

### MOD-09: Màn Hình Chờ Dừng Duyên Dáng Khi Thoát Ứng Dụng (Graceful Shutdown Overlay)

* **Mục đích:** Khi người dùng bấm nút [X] của cửa sổ hoặc chọn Thoát ứng dụng, hiển thị overlay toàn màn hình ngăn chặn tương tác mới và báo hiệu tiến độ dừng tiến trình.
* **Wireframe:**

```
+-----------------------------------------------------------------------------+
|                                                                             |
|                           [ Command Manager ]                               |
|                                                                             |
|                     Đang dừng an toàn các tiến trình...                     |
|                                                                             |
|            Đang gửi tín hiệu SIGTERM tới 3 tiến trình con đang chạy:        |
|            - PID 2841 (vite-frontend-dev): Đã thoát (Exit 0)                |
|            - PID 2845 (nestjs-backend-api): Đang dọn dẹp kết nối...         |
|            - PID 2830 (docker-postgres): Chờ tắt...                         |
|                                                                             |
|            [============>                    ]  Thời gian chờ: 4s / 8s      |
|                                                                             |
|     (Nếu tiến trình không dừng sau 8 giây, hệ thống sẽ gửi SIGKILL)         |
|                                                                             |
|                     [ Cưỡng Chế Thoát Ngay (Force Kill) ]                   |
|                                                                             |
+-----------------------------------------------------------------------------+
```

---

### MOD-10: Modal Chạy Mẫu Lệnh & Quản lý Preset (TemplateRunModal)

* **Tiêu đề:** *"Thực Thi Mẫu Lệnh: [Tên Template]"*
* **Kích thước:** 680px x 620px (Modal trung tâm có backdrop mờ).
* **Wireframe:**

```
+-----------------------------------------------------------------------------+
|  🧩 Thực Thi Mẫu Lệnh: FFmpeg Video Converter                          [X]  |
+-----------------------------------------------------------------------------+
|  Bộ giá trị đã lưu (Preset):                                                |
|  [ 📌 Chọn Preset... ▼ ]  [💾 Lưu thành Preset mới...]  [🗑 Xóa Preset]     |
|-----------------------------------------------------------------------------|
|  ĐIỀN THAM SỐ THỰC THI (PARAMETERS FORM):                                  |
|                                                                             |
|  1. File Video Đầu Vào (input) (*) [Path]                                   |
|     [ /home/user/Videos/input_sample.mp4                           ] [Duyệt]|
|                                                                             |
|  2. Mức Nén CRF (crf) [Number: 0 - 51]                                      |
|     [ 23                                                           ]        |
|     (Default: 23 | Mức CRF tiêu chuẩn cho H.264: 18 - 28)                      |
|                                                                             |
|  3. Mật Khẩu Giải Mã (secret_key) 🔒 [Secret - Không lưu Preset/History]     |
|     [ ••••••••••••••••••                                           ] [👁️]   |
|                                                                             |
|  4. File Đầu Ra (output) (*) [String]                                       |
|     [ /home/user/Videos/output_compressed.mp4                     ]        |
|-----------------------------------------------------------------------------|
|  ⚡ XEM TRƯỚC LỆNH SẼ CHẠY (RENDERED PREVIEW - Rust Generated):               |
|  +-----------------------------------------------------------------------+  |
|  | ffmpeg -i "/home/user/Videos/input_sample.mp4" -crf 23 \              |  |
|  |        -key "******" "/home/user/Videos/output_compressed.mp4"        |  |
|  +-----------------------------------------------------------------------+  |
|  [✔] An toàn chống Shell Injection (Values are shell-quoted / argv isolated)|
+-----------------------------------------------------------------------------+
|  [Hủy Bỏ]                                  [▷ Thực Thi Lệnh (Enter)]        |
+-----------------------------------------------------------------------------+
```

* **Quy tắc Nghiệp vụ & Ràng buộc UI:**
  * **Form Sinh Động:** Đơn giản hóa từ `template_param` (kiểu `string`, `number`, `enum`, `path`, `bool`). Ô kiểu `path` có nút `[Duyệt]` mở Native File Dialog.
  * **Trường Mật Khẩu (Secret Param):** Nhập qua ô password (ẩn ký tự, có toggle `[👁️]`). **Tuyệt đối không lưu vào `template_preset`** và không lưu vào DB lịch sử `run_session`/`run_event`. Khi xem trước lệnh (`template_preview`), hiển thị dạng che mờ `******`.
  * **Live Preview:** Mọi thay đổi giá trị kích hoạt IPC `template_preview` xuống Rust backend để nhận câu lệnh đã render an toàn (`shell_words::quote` cho Shell hoặc tách mảng token cho Direct Argv).
  * **Quản lý Preset:** Cho phép chọn bộ giá trị đã lưu, hoặc nhập tên để lưu preset mới qua IPC `template_presets_create`.
  * **Kích Hoạch Chạy:** Bấm `[▷ Thực Thi Lệnh]` hoặc nhấn `Enter` gọi IPC `template_run`. Backend Rust validate, tạo `run_session` + `run_event`, spawn tiến trình PTY và trả về `run_event_id` để frontend mở tab terminal tại SCR-01 Workspace.

---

### MOD-11: Modal Soạn Mẫu Lệnh & Định Nghĩa Tham Số (TemplateEditorModal)

* **Tiêu đề:** *"Tạo Mẫu Lệnh Mới"* hoặc *"Chỉnh Sửa Mẫu Lệnh: [Tên]"*
* **Kích thước:** 720px x 650px (Modal trung tâm có backdrop mờ).
* **Wireframe:**

```
+-----------------------------------------------------------------------------+
|  📝 Soạn Mẫu Lệnh & Định Nghĩa Tham Số                                 [X]  |
+-----------------------------------------------------------------------------+
|  Tên Mẫu Lệnh (*)                                                           |
|  [ FFmpeg Video Converter                                              ]    |
|                                                                             |
|  Mô Tả Vắn Tắt                                                              |
|  [ Mẫu chuyển đổi mã hóa video với các tham số chất lượng và đường dẫn ]    |
|                                                                             |
|  Phương Thức Thực Thi (*)                                                   |
|  ( ) Direct Argv (Tách token trước)   (o) Shell Execution (Quoting an toàn)|
|                                                                             |
|  Chuỗi Cấu Trúc Mẫu (Template String) (*) - Dùng {{name}} cho tham số        |
|  +-----------------------------------------------------------------------+  |
|  | ffmpeg -i {{input}} -crf {{crf}} -key {{secret_key}} {{output}}       |  |
|  +-----------------------------------------------------------------------+  |
|  [⚡ Tự Động Trích Xuất Placeholders từ Chuỗi Lệnh]                           |
|                                                                             |
|  DANH SÁCH THAM SỐ KHAI BÁO (TEMPLATE PARAMETERS):                          |
|  +-----------------------------------------------------------------------+  |
|  | THAM SỐ    | NHÃN (LABEL) | KIỂU DỮ LIỆU | MẶC ĐỊNH | REQ | SECRET | XÓA |  |
|  |------------+--------------+--------------+----------+-----+--------+-----|  |
|  | input      | File Đầu Vào | [Path   ▼]   |          | [x] | [ ]    | [X] |  |
|  | crf        | Mức Nén CRF  | [Number ▼]   | 23       | [ ] | [ ]    | [X] |  |
|  | secret_key | Mã Giải Mã   | [String ▼]   |          | [x] | [x]    | [X] |  |
|  | output     | File Đầu Ra  | [String ▼]   |          | [x] | [ ]    | [X] |  |
|  +-----------------------------------------------------------------------+  |
|  [+ Thêm Tham Số Khai Báo Mới]                                              |
+-----------------------------------------------------------------------------+
|  [Hủy Bỏ]                                          [💾 Lưu Mẫu Lệnh]        |
+-----------------------------------------------------------------------------+
```

* **Quy tắc Nghiệp vụ:**
  * **Auto Extract Placeholders:** Nút `[⚡ Tự Động Trích Xuất Placeholders]` tự động phân tích `template_string` tìm các biểu thức `{{name}}` và thêm vào danh sách tham số khai báo nếu chưa có.
  * **Quản lý Param:** Cấu hình Nhãn (Label), Kiểu dữ liệu (`String`, `Number`, `Enum`, `Path`, `Bool`), Giá trị mặc định, Cờ bắt buộc (`Required`), Cờ ẩn bí mật (`Secret`), và thứ tự `param_order`.


---

### MOD-13: Hộp Thoại Xác Nhận Thao Tác Đặc Quyền & Xóa Dữ Liệu (ConfirmDialog / Privileged Confirm Modal)

* **Tiêu đề:** *"Xác Nhận Thao Tác Đặc Quyền"* hoặc *"Xác Nhận Xóa Dữ Liệu"*
* **Kích thước:** 520px x 280px (Modal trung tâm compact có backdrop mờ).
* **Wireframe (Biến thể Hazard / Destructive):**

```
+-----------------------------------------------------------------------------+
|  ⚠️ CẢNH BÁO: XÁC NHẬN THAO TÁC NGUY HIỂM                              [X]  |
+-----------------------------------------------------------------------------+
|  [ 🛑 Icon Warning ]  Xác nhận xóa Mẫu Lệnh "FFmpeg Video Converter"?       |
|                                                                             |
|  Hành động này sẽ xóa vĩnh viễn Mẫu Lệnh cùng 2 bộ Presets tương ứng        |
|  khỏi cơ sở dữ liệu SQLite cục bộ. Thao tác này KHÔNG THỂ HỒI PHỤC.         |
|                                                                             |
|  [x] Tôi đã đọc kỹ cảnh báo và xác nhận thực hiện thao tác này.             |
+-----------------------------------------------------------------------------+
|  [ Hủy Bỏ (Esc) ]                         [ 🗑 XÁC NHẬN XÓA VĨNH VIỄN ]     |
+-----------------------------------------------------------------------------+
```

* **Wireframe (Biến thể Privileged Warning / System Action):**

```
+-----------------------------------------------------------------------------+
|  ⚡ XÁC NHẬN TÁC VỤ ĐẶC QUYỀN HỆ THỐNG                                 [X]  |
+-----------------------------------------------------------------------------+
|  [ ⚠️ Icon Alert ]  Kích hoạt Tự Khởi Động Nhóm: "Web Platform Dev"?       |
|                                                                             |
|  Nhóm lệnh sẽ tự động khởi chạy ngay khi ứng dụng mở cùng hệ điều hành.     |
|  Đảm bảo chuỗi lệnh trong nhóm an toàn và không gây xung đột tài nguyên.    |
|                                                                             |
|  [x] Xác nhận tin cậy chuỗi lệnh này (Trusted Zone).                        |
+-----------------------------------------------------------------------------+
|  [ Hủy Bỏ ]                               [ ⚡ KÍCH HOẠT AUTOSTART ]         |
+-----------------------------------------------------------------------------+
```

* **Quy tắc Nghiệp vụ & Thiết kế UI:**
  * **Hai biến thể trực quan:**
    1. **Biến thể Destructive (Đỏ / Hazard):** Áp dụng cho xóa Lệnh (`SCR-02`), xóa Template (`SCR-06`), xóa Nhóm (`SCR-03`), xóa Preset (`MOD-10`), và xóa sạch Lịch sử chạy (`SCR-04`). Nút bấm màu đỏ hazard (`--status-failed: #ef4444`). Có vạch cảnh báo sọc chéo hazard, icon `ShieldAlert` hoặc `AlertTriangle`, và hộp cảnh báo *"HÀNH ĐỘNG NÀY KHÔNG THỂ HỒI PHỤC!"*.
    2. **Biến thể Privileged Warning (Vàng / System):** Áp dụng cho Autostart, Import đè DB, Chạy lệnh Shell không sandbox. Nút bấm màu cam/vàng (`--status-warning: #f59e0b` hoặc `--primary: #744791`).
  * **Cờ Xác Nhận Bắt Buộc (`confirmed: true`):** Truyền cờ xác nhận an toàn xuống Backend Rust qua IPC để bảo vệ ranh giới vùng tin cậy (Trusted Zone).
  * **Tiêu chuẩn Hóa Toàn Hệ Thống:** Thay thế triệt để 100% mọi lệnh `window.confirm` mặc định của hệ thống/trình duyệt, hỗ trợ đóng/hủy bằng phím `Esc` và xác nhận bằng phím `Enter`.

---

### MOD-14: Hộp Thoại Đổi Tên Terminal Thủ Công (Rename Manual Terminal Modal)

#### 1. Mục đích & Vai trò
Cho phép người dùng tùy biến nhãn tên hiển thị của các tab terminal được mở thủ công (empty shell terminal PTY) trực tiếp từ giao diện Tab Strip thông qua thao tác **nháy đúp chuột (`double-click`) vào tên tab**. Tính năng này giúp người dùng dễ dàng phân biệt giữa các phiên làm việc terminal độc lập (ví dụ: `Worker Debug`, `DB Migration`, `Scratchpad`, `Vite Test`) mà không làm gián đoạn tiến trình PTY đang chạy ngầm hoặc Ring Buffer.

#### 2. Kích thước & Vị trí
* **Kích thước:** Compact modal 480px x 260px.
* **Vị trí:** Canh giữa màn hình (Center-aligned), phủ lên trên backdrop mờ (`background: rgba(11, 13, 19, 0.75); backdrop-filter: blur(8px)`).
* **Độ ưu tiên z-index:** Thuộc tầng modal (`z-index: 1050`), cao hơn Tab Strip và xterm viewport.
* **Stitch Screen Reference:** Screen ID `beabcffb357343e08f5c528b095cf2ac` tại Project `14914224436748087443`.

#### 3. Wireframe Chi tiết

```
+-----------------------------------------------------------------------------+
|  ✏️ Đổi Tên Terminal (Rename Terminal)                                 [X]  |
|  Shell PTY • PID: 3418 • PowerShell                                         |
+-----------------------------------------------------------------------------+
|  💡 Nháy đúp vào tab thủ công để đổi tên hiển thị. Tên tùy chỉnh giúp       |
|  phân biệt nhanh các phiên PTY độc lập trong không gian làm việc.            |
|                                                                             |
|  Tên Terminal Mới (*)                                               19 / 32 |
|  +-----------------------------------------------------------------------+  |
|  | Worker Debug & Test                                               (x) |  |
|  +-----------------------------------------------------------------------+  |
|                                                                             |
|  Gợi Ý Nhanh (Presets):                                                     |
|  [Terminal] [Dev Server] [Worker Debug] [Build & Watch] [Logs] [Scratchpad] |
+-----------------------------------------------------------------------------+
|  ⌨️ Nhấn Esc để hủy, Enter để lưu                  [ Hủy Bỏ ]  [💾 Lưu Tên] |
+-----------------------------------------------------------------------------+
```

#### 4. Các Thành phần Dữ liệu & Quy tắc Kiểm Thực (Validation Rules)
1. **Thông tin Ngữ cảnh (Header Context):**
   * Tiêu đề modal kèm icon chỉnh sửa/terminal (`✏️`).
   * Meta badge hiển thị loại shell (`PowerShell / Cmd / Bash`) và `PID` hiện hành của tiến trình terminal con.
   * Nút đóng nhanh `[X]` góc trên bên phải.
2. **Trường Nhập Tên (Terminal Name Input):**
   * **Giá trị khởi tạo:** Tự động điền (pre-filled) tên hiện tại của tab. Khi modal mở ra, hệ thống tự động `autofocus` và bôi đen toàn bộ chuỗi text (`select()`) để người dùng có thể gõ đè tên mới ngay lập tức.
   * **Giới hạn ký tự:** Độ dài từ 1 đến 32 ký tự, hiển thị bộ đếm ký tự thời gian thực (`counter: current / 32`).
   * **Quy tắc Kiểm thực (Validation):**
     * Không được để trống (sau khi `trim()`).
     * Không chứa ký tự xuống dòng (`\n`, `\r`) hoặc chuỗi điều khiển ANSI.
     * Nếu chuỗi rỗng: vô hiệu hóa nút "Lưu Tên" và hiển thị cảnh báo đỏ *"Tên terminal không được để trống"*.
   * Nút xóa nhanh nội dung `(x)` (Clear icon) bên trong ô input khi có văn bản.
3. **Thẻ Gợi Ý Nhanh (Preset Chips / Quick Tags):**
   * Cung cấp các nhãn thường dùng: `[Terminal]`, `[Dev Server]`, `[Worker Debug]`, `[Build & Watch]`, `[API Test]`, `[Logs]`, `[Scratchpad]`.
   * Click vào một chip sẽ điền ngay tên đó vào ô input và focus lại để người dùng điều chỉnh thêm nếu muốn.
4. **Hành động & Phím Tắt (Actions & Shortcuts):**
   * **Nút "Lưu Tên" (`Enter`):** Lưu tên mới vào thuộc tính `tab.name` của tab hiện hành trong bộ nhớ Vue State (`openTabs`). Đóng modal và hiển thị Toast nhẹ: *"Đã đổi tên tab thành: [Tên mới]"*.
   * **Nút "Hủy Bỏ" (`Esc`):** Hủy thao tác, giữ nguyên tên cũ và đóng modal.
   * Click ra ngoài vùng backdrop mờ tương đương với lệnh Hủy (`Esc`).

#### 5. Phạm vi Hiệu lực & Lưu trữ Trạng thái (Lifecycle & State Scope)
* **In-Memory Tab Scope:** Tên tùy chỉnh được lưu trữ trực tiếp trong mảng trạng thái `openTabs: OpenTabItem[]` ở component [DockHost.vue](../src/components/terminal/DockHost.vue).
* **Không làm gián đoạn PTY:** Thao tác đổi tên chỉ tác động đến lớp hiển thị của Tab Strip (DOM label và title attribute), hoàn toàn **không khởi động lại tiến trình, không gián đoạn stream dữ liệu PTY hay can thiệp vào Ring Buffer**.
* **Phân định rõ ràng:** Tab của `command_definition` lấy tên theo DB SQLite; chỉ tab mở thủ công từ nút `[+ Terminal mới]` mới có cờ `isManual: true` để cho phép đổi tên.

---

### MOD-15: Hộp Thoại Nhập Liệu Nhanh & Xác Nhận Tương Tác (PromptDialog / Quick Prompt Modal)

#### 1. Mục đích & Vai trò
Thay thế triệt để các hộp thoại mặc định của trình duyệt (`window.prompt`, `window.alert`) bằng modal tùy chỉnh mang phong cách **Technical Precision Dark**. Hộp thoại này phục vụ các luồng nhập liệu chuỗi ngắn, tức thì có kiểm thực (single-input inline prompt) như:
* Lưu một dòng lịch sử thực thi thành **Lệnh mới** vào Thư Viện Lệnh (`HistoryView -> saveAsCommand`).
* Lưu một dòng lịch sử shell thành **Mẫu Lệnh Shell mới** (`HistoryView -> saveAsTemplate`).
* Lưu bộ giá trị tham số cấu hình hiện tại thành **Preset mới** (`TemplateRunModal -> promptSavePreset`).

#### 2. Kích thước & Vị trí
* **Kích thước:** Compact modal 480px x 240px (co giãn linh hoạt theo nội dung gợi ý/lỗi).
* **Vị trí:** Canh giữa màn hình (Center-aligned), phủ lên trên backdrop mờ (`background: rgba(11, 13, 19, 0.8); backdrop-filter: blur(6px)`).
* **Độ ưu tiên z-index:** Thuộc tầng modal (`z-index: 120`), ngang hàng với ConfirmDialog và các modal cấu hình hệ thống.
* **Stitch Screen Reference:** Screen ID `223e53ac59e44c9381610af4eba20ac1` tại Project `14914224436748087443`.

#### 3. Wireframe Chi tiết

##### Biến thể 1: Lưu Câu Lệnh Mới / Mẫu Lệnh từ Lịch Sử (Save As Command / Template)
```
+-----------------------------------------------------------------------------+
|  ✏️ LƯU LỆNH MỚI TỪ LỊCH SỬ                                            [X]  |
|  MOD-15 • Technical Input Gate • Shell History Replay                       |
+-----------------------------------------------------------------------------+
|  💡 Nhập tên định danh gợi nhớ để lưu câu lệnh này vào Thư Viện Lệnh.      |
|                                                                             |
|  Tên Câu Lệnh Mới (*)                                               18 / 64 |
|  +-----------------------------------------------------------------------+  |
|  | cargo test --lib --features desktop                               (x) |  |
|  +-----------------------------------------------------------------------+  |
|  ⚠️ Tên câu lệnh không được để trống hoặc chỉ chứa khoảng trắng.            |
+-----------------------------------------------------------------------------+
|  ⌨️ Nhấn Esc để hủy, Enter để lưu                  [ Hủy Bỏ ]   [💾 Lưu Lại] |
+-----------------------------------------------------------------------------+
```

##### Biến thể 2: Lưu Bộ Tham Số Mẫu Lệnh (Save Template Preset)
```
+-----------------------------------------------------------------------------+
|  🔖 LƯU BỘ THAM SỐ PRESET                                              [X]  |
|  MOD-15 • Parameter Snapshot Gate • FFmpeg Transcoder                       |
+-----------------------------------------------------------------------------+
|  💡 Lưu lại các giá trị tham số hiện thời thành một Preset tái sử dụng.     |
|                                                                             |
|  Tên Preset Mới (*)                                                 12 / 32 |
|  +-----------------------------------------------------------------------+  |
|  | Fast 1080p Web                                                    (x) |  |
|  +-----------------------------------------------------------------------+  |
+-----------------------------------------------------------------------------+
|  ⌨️ Nhấn Esc để hủy, Enter để lưu                  [ Hủy Bỏ ]  [💾 Lưu Preset]|
+-----------------------------------------------------------------------------+
```

#### 4. Các Thành phần Dữ liệu & Quy tắc Kiểm Thực (Validation Rules)
1. **Thông tin Ngữ cảnh (Header Context):**
   * Tiêu đề modal kèm icon biểu trưng (`✏️ Edit3`, `🔖 Bookmark`, `Terminal`).
   * Subtitle kỹ thuật định danh nguồn gọi (`MOD-15 • Interactive Input Gate`).
   * Nút đóng nhanh `[X]` góc trên bên phải.
2. **Trường Nhập Liệu (Input Field):**
   * **Tự động kích hoạt (Autofocus & Select):** Ngay khi modal hiển thị, con trỏ tự động focus vào ô input và bôi đen toàn bộ giá trị ban đầu (`select()`) để người dùng có thể gõ đè ngay mà không cần dùng chuột.
   * **Nút xóa nhanh `(x)` (Clear Button):** Xuất hiện khi có văn bản trong ô input, click sẽ xóa sạch nội dung và giữ focus.
   * **Bộ đếm ký tự (Character Counter):** Hiển thị thời gian thực theo định dạng `current / maxLength`.
   * **Kiểm thực dữ liệu (Live Validation):**
     * Không được để trống hoặc chỉ toàn khoảng trắng (`value.trim().length > 0`).
     * Độ dài tối đa khống chế theo prop `maxLength` (mặc định 64 ký tự).
     * Loại bỏ các ký tự xuống dòng (`\r`, `\n`).
     * Khi không hợp lệ: Hiển thị cảnh báo lỗi màu đỏ (`--status-failed: #ef4444`) và vô hiệu hóa nút Submit (`disabled: true`).
3. **Phím Tắt & Tương Tác Bàn Phím (Keyboard UX):**
   * **Phím `Enter`:** Tương đương bấm nút Xác Nhận / Lưu (nếu giá trị hợp lệ).
   * **Phím `Esc`:** Hủy bỏ thao tác và đóng modal ngay lập tức.
   * **Backdrop Click:** Click ra ngoài vùng modal tương đương lệnh Hủy (`Esc`).
4. **Xử lý Thông báo & Lỗi (Error Handling):**
   * Thay thế hoàn toàn `window.alert(...)` bằng thông báo lỗi trực tiếp trên giao diện hoặc inline error message, đảm bảo trải nghiệm người dùng liền mạch không bị chặn bởi pop-up hệ điều hành.

---

### MOD-16: Hộp Thoại Ghi Phím Tắt (Keybinding Capture Modal)

#### 1. Mục đích & Vai trò
Ghi một tổ hợp phím mới cho một tác vụ ở tab Phím Tắt (SCR-05 mục 3), kiểm tra hợp lệ và báo xung đột trước khi lưu. Modal mở khi bấm `✎`, nháy đúp vào hàng, nhấn `Enter` trên hàng, hoặc chọn "Thêm phím" (lúc đó modal thêm binding mới thay vì thay binding cũ).

#### 2. Kích thước & Vị trí
Rộng 460px, căn giữa màn hình, nền mờ. Dùng chung khung modal với MOD-14 và MOD-15.
* **Stitch Screen Reference:** Screen ID `aa0bb46697ef4c088513deb9076db865` tại Project `14914224436748087443`.

#### 3. Wireframe Chi tiết

```
+------------------------------------------------------------+
| Đổi phím tắt: Chia đôi panel sang phải                 [X] |
| workspace.splitRight                                       |
+------------------------------------------------------------+
|  Nhấn tổ hợp phím mong muốn, rồi nhấn Enter để lưu.        |
|                                                            |
|        +------------------------------------------+        |
|        |      [Ctrl]  +  [Shift]  +  [R]          |        |  <- vùng ghi, autofocus
|        +------------------------------------------+        |
|                                                            |
|  Phạm vi:  [ Workspace                    ▼ ]              |
|                                                            |
|  ⚠ Phím này đang được dùng bởi:                            |
|     • Mở terminal mới — Workspace (Người dùng)             |
|     Lưu sẽ khiến tác vụ trên không chạy bằng phím này.     |
|                                                            |
+------------------------------------------------------------+
|                        [ Hủy (Esc) ]   [ Lưu (Enter) ]     |
+------------------------------------------------------------+
```

#### 4. Quy tắc Tương tác
1. **Ghi phím:**
   * Vùng ghi nhận mọi `keydown` và hiển thị tổ hợp **mới nhất** đủ modifier + phím chính.
   * Khi người dùng mới giữ modifier, vùng ghi hiện tạm `[Ctrl] + …`.
   * Mọi phím bị `preventDefault`, kể cả `Ctrl+W` và `Ctrl+Q`. Dispatcher toàn cục tạm dừng trong lúc modal mở.
   * Bỏ qua sự kiện IME (`isComposing`, `Process`, `229`).
2. **Phím điều khiển modal:**
   * `Enter` và `Esc` **đơn** (không kèm modifier) là Lưu và Hủy, không bị ghi thành phím tắt.
   * Muốn gán `Ctrl+Enter` thì vẫn ghi được, vì có modifier.
3. **Kiểm tra hợp lệ** theo SCR-05 mục 3.6, chạy lại mỗi khi phím hoặc phạm vi thay đổi:
   * Phím bị khóa, hoặc thiếu modifier ở phạm vi `global`/`workspace`: hiện thông báo đỏ và vô hiệu nút Lưu.
   * Phím dành cho shell: hiện cảnh báo vàng nhưng vẫn cho lưu.
   * Có xung đột: hiện cảnh báo vàng liệt kê các tác vụ đang dùng phím đó. Vẫn cho lưu, sau đó hai hàng hiện ⚠ trong bảng.
   * Phím trùng đúng binding hiện tại: nút Lưu đổi thành "Không đổi", và bấm sẽ chỉ đóng modal.
4. **Phạm vi:**
   * Mặc định lấy phạm vi của binding đang sửa.
   * Dropdown chỉ cho các phạm vi mà tác vụ có handler, ví dụ `workspace.*` không thể chọn `explorer`.
5. **Lưu:**
   * Ghi override (mục 3.5) và áp dụng ngay.
   * Đóng modal, cuộn bảng tới hàng vừa sửa và highlight hàng đó 1.5 giây.

---

### MOD-17: Modal Thêm / Sửa Máy Chủ SSH (SSH Host Editor)

#### 1. Mục đích & Vai trò
Tạo hoặc sửa một host profile ở SCR-07. Mở từ `[+ Thêm]`, `⋯ → Sửa`, `⋯ → Nhân bản` (điền sẵn, tên thêm hậu tố "(bản sao)"), hoặc từ hàng đã chọn trong màn Nhập `~/.ssh/config`.

#### 2. Kích thước & Vị trí
Rộng 560px, căn giữa, nền mờ, dùng chung khung modal với MOD-02.
* **Stitch Screen Reference:** Screen ID `1cc2e20a0651434d8304fc6f64c6755d` tại Project `14914224436748087443`.

#### 3. Wireframe Chi tiết

```
+------------------------------------------------------------------+
| Thêm máy chủ SSH                                             [X] |
+------------------------------------------------------------------+
|  Tên hiển thị *   [ prod-api                                   ] |
|  Máy chủ *        [ 10.0.4.12                ]  Cổng [ 22    ]   |
|  Người dùng *     [ deploy                                     ] |
|                                                                  |
|  Xác thực         (•) Tự động  ( ) Agent  ( ) Khóa  ( ) Mật khẩu |
|  Khóa riêng       [ Tệp khóa | Dán nội dung khóa ]               |  <- hiện khi Tự động / Khóa
|  Tệp khóa         [ ~/.ssh/id_ed25519                 ] [Chọn…]  |  <- nguồn = Tệp khóa
|  Nội dung khóa    +--------------------------------------------+ |  <- nguồn = Dán nội dung khóa
|                   | -----BEGIN OPENSSH PRIVATE KEY-----        | |
|                   +--------------------------------------------+ |
|  Passphrase       [ ••••••••                              ] [👁] |  <- hiện khi Tự động / Khóa
|  Mật khẩu         [ ••••••••                              ] [👁] |  <- hiện khi Tự động / Mật khẩu
|                   [x] Lưu mật khẩu                               |
|                       Nơi lưu: (•) Keyring hệ điều hành          |
|                                ( ) Cơ sở dữ liệu của app (SQLite)|
|                       ⓘ Mã hóa bằng khóa riêng của máy này, không |  <- hiện khi chọn SQLite
|                         theo bản sao lưu sang máy khác.          |
|                                                                  |
|  Đi qua (jump)    [ — Không —                               ▼ ]  |
|  Thư mục mặc định [ /var/www/app                               ] |
|  Màu nhận diện    (●)(●)(●)(●)(●)(●)( ) Không                    |
|  Tag              [ prod ×] [ api ×] [ thêm tag…   ]             |
|                                                                  |
|  ▸ Nâng cao                                                      |
|     [ ] Chuyển tiếp agent (agent forwarding)                     |
|         ⚠ Người có root trên máy này dùng được agent của bạn.    |
|     [ ] Dùng OpenSSH hệ thống (không có trình quản lý file)      |
|         Lệnh chạy: ssh -p 22 deploy@10.0.4.12                    |
|     [Quên host key]  (chỉ xóa trong known_hosts của app)         |
+------------------------------------------------------------------+
| [Kiểm tra kết nối]  ✓ Host key · ✓ Xác thực · ✓ SFTP             |
|                                         [ Hủy ]   [ Lưu (Ctrl+Enter) ] |
+------------------------------------------------------------------+
```

#### 4. Quy tắc Tương tác
1. **Ô bắt buộc:** Tên, Máy chủ, Người dùng.
   * `Máy chủ` nhận hostname, IPv4 hoặc IPv6 (không cần ngoặc vuông). Dán `user@host:port` vào ô này thì tự tách sang 3 ô.
   * Cổng 1–65535.
   * Tên trùng host khác chỉ là cảnh báo vàng, vẫn cho lưu.
2. **Mật khẩu:**
   * Checkbox **"Lưu mật khẩu"** mặc định **tắt** (trừ khi dùng nội dung khóa dán vào). Tắt = không lưu ở đâu cả, mỗi lần kết nối app hỏi bằng MOD-19.
   * Bật thì chọn nơi lưu. Mặc định là Keyring nếu khả dụng (`ssh_secret_status`); nếu không, lựa chọn Keyring bị mờ kèm chú thích "Không tìm thấy keyring trên máy này" và chọn sẵn SQLite.
   * Ô mật khẩu chỉ gửi xuống Rust khi bấm Lưu; Rust ghi vào nơi đã chọn và **không** trả về frontend.
   * Khi sửa host đã có mật khẩu, ô hiện `••••••••` giả. Để nguyên = giữ mật khẩu cũ; xóa trắng rồi lưu hoặc bỏ checkbox = quên mật khẩu.
   * Đổi nơi lưu (Keyring ⇄ SQLite) với ô để nguyên: Rust chuyển mật khẩu cũ sang nơi mới, không cần nhập lại.
   * Áp dụng tương tự cho **passphrase** của khóa.
   * Ô mật khẩu và passphrase luôn hiện theo phương thức xác thực. Khi không lưu, giá trị chỉ dùng cho "Kiểm tra kết nối"; lúc kết nối thật, app hỏi bằng MOD-19.
3. **Nguồn khóa riêng** (`key_source`):
   * **Tệp khóa** (`file`): dùng `key_path`, để trống thì thử `~/.ssh/id_ed25519`, `id_ecdsa`, `id_rsa`.
   * **Dán nội dung khóa** (`content`): nội dung khóa OpenSSH/PEM được lưu như mật khẩu (`ssh_secret.kind = 'private_key'`), nên checkbox "Lưu" bị khóa ở trạng thái bật. Khóa được kiểm tra trước khi lưu; khóa có passphrase vẫn nhận, passphrase hỏi khi đăng nhập. Khóa PuTTY `.ppk` bị từ chối kèm hướng dẫn xuất sang OpenSSH.
   * Windows Credential Manager chỉ chứa được ~2,5 KB, nên khóa RSA 4096 phải lưu trong SQLite.
   * "Dùng OpenSSH hệ thống" chỉ đi với Tệp khóa.
   * Chuyển về Tệp khóa thì nội dung khóa đã lưu bị xóa.
4. **Jump host:** dropdown chỉ liệt kê host khác không dùng OpenSSH hệ thống, loại các host sẽ tạo vòng lặp hoặc làm chuỗi vượt 5 chặng, và ghi cả chuỗi (`bastion → inner`).
5. **Kiểm tra kết nối:**
   * Chạy với giá trị **đang nhập** (chưa lưu), kể cả mật khẩu, passphrase và nội dung khóa. Có thể mở MOD-18/MOD-19 trong lúc kiểm tra.
   * Đang chạy thì nút đổi thành `[Hủy kiểm tra]`.
6. **Lưu:** `Ctrl+Enter` hoặc nút Lưu. `Esc` hủy; nếu form đã sửa thì hỏi "Bỏ thay đổi?".

---

### MOD-18: Hộp Thoại Xác Minh Host Key (Host Key Verification)

#### 1. Mục đích & Vai trò
Chặn kết nối khi khóa của server chưa từng thấy hoặc đã thay đổi, đúng tinh thần "Vùng tin cậy" (1.1.5). Do sự kiện `ssh-hostkey-request` mở ra, ở bất kỳ màn hình nào.
* **Stitch Screen Reference:** Screen ID `508a57936ad841b49bac016c9094a9ca` tại Project `14914224436748087443`.

#### 2. Wireframe Chi tiết

**a) Khóa lạ (lần đầu kết nối):**

```
+------------------------------------------------------------+
| Xác minh máy chủ mới                                   [X] |
+------------------------------------------------------------+
|  Lần đầu kết nối tới prod-api (10.0.4.12:22).              |
|  Hãy đối chiếu dấu vân tay với quản trị viên máy chủ:      |
|                                                            |
|    Loại khóa:  ED25519                                     |
|    SHA256:     nThbg6kXUpJWGl7E1IGOCspRomTxdCARLviKw6E5SY8 |  <- mono, chọn & copy được
|                                                            |
|  [x] Ghi nhớ khóa này                                      |
+------------------------------------------------------------+
|                         [ Hủy kết nối ]   [ Tin cậy & kết nối ] |
+------------------------------------------------------------+
```

**b) Khóa đã thay đổi:**

```
+------------------------------------------------------------+
| ⛔ Khóa máy chủ đã thay đổi                            [X] |
+------------------------------------------------------------+
|  Khóa của 10.0.4.12:22 KHÁC với khóa đã lưu.               |
|  Có thể server vừa cài lại, hoặc có kẻ đang chặn kết nối.  |
|                                                            |
|    Đã lưu:  ED25519  SHA256:nThbg6kX…5SY8  (~/.ssh/known_hosts:14) |
|    Hiện tại: ED25519 SHA256:Qm9yZWQg…bG9s                  |
|                                                            |
|  Kết nối đã bị hủy. Nếu chắc chắn server đã đổi khóa, xóa  |
|  khóa cũ trong Sửa máy chủ → Nâng cao → Quên host key.     |
+------------------------------------------------------------+
|                                               [ Đóng ]     |
+------------------------------------------------------------+
```

#### 3. Quy tắc Tương tác
1. **Khóa lạ:**
   * Nút mặc định (focus khi mở) là **Hủy kết nối**, không phải "Tin cậy", để `Enter` vô tình không chấp nhận khóa.
   * Bỏ chọn "Ghi nhớ" = tin cậy cho lần này, không ghi file.
2. **Khóa đổi:**
   * Không có nút kết nối. "Quên host key" chỉ xóa dòng trong `known_hosts` **của app**.
   * Nếu khóa cũ nằm trong `~/.ssh/known_hosts` thì hiện đường dẫn và số dòng để người dùng tự sửa; app không ghi vào file đó.
3. **Nhiều yêu cầu cùng lúc** (mở nhiều tab tới cùng host): chỉ hiện một hộp; câu trả lời áp dụng cho mọi yêu cầu đang chờ của host đó.

---

### MOD-19: Hộp Thoại Xác Thực SSH (Password / Passphrase / OTP)

#### 1. Mục đích & Vai trò
Hỏi thông tin bí mật khi kết nối: mật khẩu, passphrase của khóa, hoặc các câu hỏi keyboard-interactive (mã OTP, 2FA). Do sự kiện `ssh-auth-request` mở ra. Mở rộng từ khung PromptDialog (MOD-15), có hỗ trợ nhiều ô.
* **Stitch Screen Reference:** Screen ID `1a27bb7ff77b47f4815808cc4c034f15` tại Project `14914224436748087443`.

#### 2. Wireframe Chi tiết

```
+------------------------------------------------------------+
| Đăng nhập deploy@prod-api                              [X] |
+------------------------------------------------------------+
|  Máy chủ yêu cầu:                                          |
|    Password:              [ ••••••••••              ] [👁] |
|    Verification code:     [ 482913                  ]      |  <- echo = true thì hiện chữ
|                                                            |
|  [x] Lưu mật khẩu   vào: [ Keyring hệ điều hành     ▼ ]   |  <- chỉ với ô mật khẩu/passphrase
|  ✗ Sai mật khẩu (lần 1/3)                                  |
+------------------------------------------------------------+
|                                    [ Hủy ]   [ Đăng nhập ] |
+------------------------------------------------------------+
```

#### 3. Quy tắc Tương tác
1. **Hiển thị nhãn:** nhãn mỗi ô lấy nguyên văn từ server (keyboard-interactive). Server gửi `echo=false` thì ô ẩn ký tự.
2. **Lưu mật khẩu:**
   * Checkbox và dropdown nơi lưu (Keyring / SQLite) giống MOD-17; mặc định lấy theo `secret_store` hiện tại của host, host chưa lưu thì checkbox tắt.
   * Chỉ áp dụng cho **mật khẩu đăng nhập** và **passphrase của khóa**, không bao giờ cho OTP.
   * Chỉ lưu sau khi xác thực **thành công**.
3. **Sai:** hiện lỗi đỏ dưới ô, xóa ô mật khẩu và focus lại. Sau 3 lần (hoặc khi server đóng kết nối) thì đóng hộp; tab hiện banner "Xác thực thất bại" kèm `[Thử lại]`.
4. **Hủy:** gửi `answers: []`. Kết nối dừng, tab hiện "Đã hủy đăng nhập".
5. **Xử lý giá trị nhập:**
   * Không dùng `v-model` lưu lâu: ô được xóa ngay khi hộp đóng.
   * Giá trị không đi qua store/log nào của frontend.
   * Dispatcher phím tắt đã bỏ qua phạm vi modal, nên `Ctrl+Shift+V` không dán nhầm vào terminal phía sau.

---

### MOD-20: Hộp Thoại Xung Đột Tệp Khi Truyền (Transfer Conflict)

#### 1. Mục đích & Vai trò
Hỏi cách xử lý khi tệp đích đã tồn tại. Do sự kiện `transfer-conflict` mở ra. Các tệp không xung đột trong cùng job vẫn chạy tiếp.
* **Stitch Screen Reference:** Screen ID `d97ef28f285549d78f858799be271d14` tại Project `14914224436748087443`.

#### 2. Wireframe Chi tiết

```
+------------------------------------------------------------+
| Tệp đã tồn tại                                         [X] |
+------------------------------------------------------------+
|  prod-api:/var/www/app/public/app.js                       |
|                                                            |
|               KÍCH THƯỚC     SỬA ĐỔI                       |
|   Mới (local)   1.2 MB       Hôm nay 14:05   ← mới hơn     |
|   Đang có       1.1 MB       Hôm qua 09:12                 |
|                                                            |
|   (•) Ghi đè                                               |
|   ( ) Ghi đè nếu tệp mới hơn                               |
|   ( ) Bỏ qua                                               |
|   ( ) Giữ cả hai → app (1).js                              |
|                                                            |
|   [x] Áp dụng cho 6 xung đột còn lại trong job này         |
+------------------------------------------------------------+
|                          [ Hủy cả job ]   [ Tiếp tục ]     |
+------------------------------------------------------------+
```

#### 3. Quy tắc Tương tác
1. **Lựa chọn mặc định:**
   * Mặc định là **Ghi đè nếu tệp mới hơn** khi tệp mới có mtime lớn hơn; ngược lại là **Bỏ qua**.
   * Lựa chọn cuối cùng của người dùng được nhớ trong phiên làm việc (không lưu DB).
2. **Áp dụng cho các xung đột còn lại:** ô này chỉ hiện khi còn ≥ 1 xung đột khác. Bật lên thì các xung đột sau không hỏi nữa.
3. **Xung đột kiểu khác loại** (thư mục gặp tệp cùng tên hoặc ngược lại):
   * Chỉ cho **Bỏ qua** hoặc **Giữ cả hai**; không cho ghi đè.
   * Thư mục gặp thư mục thì gộp, không hỏi.
4. **Đóng hộp:** `Esc` / `[X]` = Bỏ qua tệp này (không hủy cả job).

---

### MOD-21: Modal Tạo Lượt Chạy Agent (New Agent Run)

#### 1. Mục đích & Vai trò
Bắt đầu một lượt chạy trong SCR-09: nhập yêu cầu, chọn leader và bảng vai → CLI, giới hạn.
* **Stitch Screen Reference:** Screen ID `b7f57e3b8a47470e9fe75d7dc03de5b9` tại Project `14914224436748087443`.

#### 2. Wireframe Chi tiết
```
+------------------------------------------------------------------+
| 🤖 Lượt Chạy Mới — ~/projects/shop (feat/cart)               [X] |
+------------------------------------------------------------------+
|  Yêu cầu *                                                       |
|  [ Thêm giỏ hàng có mã giảm giá, áp dụng khi thanh toán...     ] |
|  [                                                              ] |
|  Đội mẫu   [ Claude lãnh đạo · Codex BE · Agy FE           ▼ ]   |
|  Leader    [ claude (Opus) ▼ ]                                   |
|  Vai       backend  [ codex ▼ ]   frontend [ agy ▼ ]   [+ Vai]   |
|  Cổng duyệt  [✓] Duyệt thiết kế & kế hoạch   [✓] Duyệt trước merge |
|  Giới hạn  Song song [2]  Vòng review [3]  Lượt gọi [60]  ⏱ [20] phút |
|  ⚠ agy đang bật "Tự duyệt mọi thứ" (Đội & CLI)                    |
+------------------------------------------------------------------+
|                                   [Hủy]   [▶ Bắt đầu thiết kế]   |
+------------------------------------------------------------------+
```

#### 3. Quy tắc Tương tác
* CLI chưa cài hoặc *Thử* thất bại thì mờ trong danh sách, có lý do khi rê chuột.
* Cây làm việc chưa sạch → cảnh báo vàng, vẫn cho bắt đầu (dùng commit hiện tại).
* Hai cổng duyệt bật mặc định; tắt cổng 2 cần xác nhận thêm.

---

### MOD-22: Cổng 1 — Duyệt Thiết Kế & Kế Hoạch (Plan Gate)
* **Stitch Screen Reference:** Screen ID `367c110974104938b34279ee8cb6adb0` tại Project `14914224436748087443`.

#### 1. Wireframe Chi tiết
```
+--------------------------------------------------------------------------------+
| ⛩ Duyệt Thiết Kế & Kế Hoạch — "Giỏ hàng"                                  [X] |
+---------------------------------------+----------------------------------------+
| [Thiết kế] [API contract]             | Task (4)                         [+]   |
|  ## Phạm vi                           |  ⠿ schema   backend  [codex ▼] ✎ 🗑     |
|  ...markdown, sửa được...             |  ⠿ api-cart backend  [codex ▼] ✎ 🗑  ← schema |
|                                       |  ⠿ ui-cart  frontend [agy   ▼] ✎ 🗑  ← api-cart(contract) |
|                                       |  ⠿ e2e      test     [claude▼] ✎ 🗑  ← api-cart, ui-cart |
+---------------------------------------+----------------------------------------+
| Góp ý cho leader: [ Tách coupon thành task riêng...                          ] |
|                     [Bỏ lượt chạy]   [↻ Gửi góp ý, làm lại]   [✓ Duyệt & Triển khai] |
+--------------------------------------------------------------------------------+
```
#### 2. Quy tắc Tương tác
* Sửa tay thiết kế/task được lưu như bản đã duyệt; *Gửi góp ý* gọi lại leader trong cùng phiên kèm các chỉnh sửa tay.
* Phụ thuộc vòng hoặc task trỏ tới key không tồn tại → chặn nút Duyệt, đánh dấu đỏ.
* Đóng hộp = giữ lượt chạy ở trạng thái "Chờ duyệt" (mở lại từ SCR-09).

---

### MOD-23: Cổng 2 — Duyệt Merge & Quản Lý Nhánh (Merge Gate)
* **Stitch Screen Reference:** Screen ID `847c135b7b7d439da1370172111ad96d` tại Project `14914224436748087443`.

#### 1. Wireframe Chi tiết
```
+----------------------------------------------------------------------------------------------------+
| ⛩ Cổng 2: Duyệt Merge — "Thêm giỏ hàng có mã giảm giá"                                         [X] |
| ⑂ cm/7f3a/integration → [be:develop] [fe:develop] [docs:main] (bọc wrap mềm, max-height 60px)   │
| Các task đã xong trên nhánh tích hợp. Chọn cách đưa vào nhánh gốc cục bộ hoặc đẩy PR.              |
+----------------------------------------------------------------------------------------------------+
|  [ 4 task đã merge ]  [ 23 tệp thay đổi ]  [ +612 / -88 dòng ]  [ 412k token (~$3.10) ]            |
|                                                                                                    |
|  Kiểm tra tích hợp:  [cargo test ✓]   [pnpm build ✓]   [pnpm lint ✓]                               |
|                                                                                                    |
|  Danh sách Task:                                                                                   |
|  ▸ schema    ✓ duyệt vòng 1 — Bảng cart & coupon migration                                         |
|  ▸ api-cart  ✓ duyệt vòng 3 — API endpoint POST /cart/apply-coupon (2 góp ý "should" đã giải quyết) |
|  ▸ ui-cart   ✓ duyệt vòng 1 — Component Vue giỏ hàng                                               |
|  ▸ e2e       ✓ duyệt vòng 2 — Kiểm thử luồng thanh toán E2E                                        |
|                                                                                                    |
|  Thao tác kiểm tra: [Xem toàn bộ diff]   [Terminal tại worktree tích hợp]                          |
+----------------------------------------------------------------------------------------------------+
| [Bỏ lượt chạy]                                   [Tùy chọn khác ▾]  [✓ Merge vào nhánh gốc (local)] |
|                                                  ┌───────────────────────────────────────────────┐ │
|                                                  │ ▲ Dropdown mở hướng lên (Upward Menu):        │ │
|                                                  │ • Push & tạo PR (mở modal MOD-31)             │ │
|                                                  │ • Đã có PR… (gắn link PR thủ công MOD-31)     │ │
|                                                  │ • Giữ nhánh, tự xử lý (không merge local)     │ │
|                                                  │ ───────────────────────────────────────────── │ │
|                                                  │ • Bỏ lượt chạy (xóa nhánh & worktree)         │ │
|                                                  └───────────────────────────────────────────────┘ │
+----------------------------------------------------------------------------------------------------+
```
#### 2. Quy tắc Tương tác & Chống Vỡ Layout
* **Header bảo vệ nút Đóng `[X]`:** Box lộ trình nhánh (`.branch-route-box`) được tách độc lập dưới tiêu đề, cho phép `flex-wrap: wrap`, giới hạn `max-height: 60px` kèm thanh cuộn mượt. Nút `[X]` có `flex-shrink: 0`, cố định góc phải và không bao giờ bị tràn ngoài màn hình khi dự án có nhiều repo.
* **Footer thu gọn bằng Dropdown:** Hành động chính là `Merge vào nhánh gốc (local)` nổi bật bên phải và `Bỏ lượt chạy` ở bên trái. Các tác vụ đẩy Git / giữ nhánh được đưa vào menu xổ hướng lên (`.action-dropdown-menu`), tránh tình trạng 5 nút nằm ngang chen chúc làm bung footer.
* **Xử lý xung đột:** Nhánh gốc có commit mới kể từ lúc bắt đầu → merge thử trước; xung đột thì không merge, chuyển "Giữ nhánh" và báo các tệp xung đột.

---

### MOD-24: Cổng 0 — Duyệt Nghiên Cứu & QA (QA Gate Modal)
* **Stitch Screen Reference:** Screen ID `72ccf9f2a29e4334be2819330357c484` tại Project `14914224436748087443`.

#### 1. Mục đích & Vai trò
Cho phép người dùng xem xét các phát hiện ban đầu của leader về codebase (các file liên quan, kiến trúc hiện tại, các rủi ro) và trả lời các câu hỏi làm rõ (clarification questions) trước khi leader chốt thiết kế & kế hoạch.

#### 2. Wireframe Chi tiết
```
+------------------------------------------------------------------------------------+
| ⛩ Cổng 0: Nghiên Cứu Codebase & Làm Rõ Yêu Cầu (QA Gate)                      [X] |
+------------------------------------------------------------------------------------+
|  [Báo cáo tìm hiểu]  [Câu hỏi làm rõ (2)]                                          |
|                                                                                    |
|  ## Báo cáo tìm hiểu của Leader                                                    |
|  - Cấu trúc thư mục: Phát hiện 2 repo `backend/` (Rust) và `frontend/` (Vue 3).     |
|  - File liên quan: `src-tauri/src/cart.rs`, `src/views/CartView.vue`.              |
|  - Rủi ro phát hiện: Chưa có bảng lưu mã giảm giá hết hạn trong SQLite.            |
|                                                                                    |
|  ## Câu hỏi từ Leader:                                                             |
|  1. Mã giảm giá có áp dụng đồng thời với chương trình khuyến mãi khác không?       |
|     Trả lời: [ Không, chỉ áp dụng 1 mã duy nhất cho mỗi đơn hàng                ] |
|  2. Khi mã hết hạn cần hiển thị thông báo lỗi cụ thể hay chung chung?              |
|     Trả lời: [ Báo rõ "Mã đã hết hạn sử dụng vào ngày DD/MM"                     ] |
+------------------------------------------------------------------------------------+
| [Bỏ lượt chạy]                                    [Gửi trả lời & Sang Thiết kế →]  |
+------------------------------------------------------------------------------------+
```

---

### MOD-25: Thiết Lập Lượt Chạy & Quản Lý Giới Hạn (Run Models & Limits Modal)
* **Stitch Screen Reference:** Screen ID `6d486e8bffe44df5b8a1d172dbc6c0f4` tại Project `14914224436748087443`.

#### 1. Mục đích & Vai trò
Tùy chỉnh model AI, mức độ tư duy (effort), số lượng worker song song, ngân sách USD tối đa và ngưỡng hạn mức rate-limit cho lượt chạy hiện tại. Có thể mở bất cứ lúc nào khi lượt chạy đang tạm dừng, chờ duyệt hoặc gặp lỗi.

#### 2. Wireframe Chi tiết
```
+------------------------------------------------------------------------------------+
| ⚙ Thiết Lập Lượt Chạy: "Thêm giỏ hàng có mã giảm giá"                          [X] |
+------------------------------------------------------------------------------------+
|  CẤU HÌNH MODEL & EFFORT THEO VAI                                                  |
|  Leader (Thiết kế / Review)   [ claude (Opus 4.5)                  ▼ ]  Effort [High ▼] |
|  backend worker               [ codex (gpt-5-codex)                ▼ ]  Effort [Med  ▼] |
|  frontend worker              [ agy (gemini-2.5-pro)               ▼ ]  Effort [Med  ▼] |
|                                                                                    |
|  GIỚI HẠN AN TOÀN & TIẾT KIỆM CHI PHÍ                                              |
|  Worker chạy song song tối đa [ 2 ] worker (1-5)                                   |
|  Thời gian tối đa mỗi lượt    [ 20 ] phút (5-600)                                  |
|  Số vòng review tối đa        [ 3 ] vòng                                           |
|  Ngân sách USD tối đa         [ $5.00 ]                                            |
|  Ngưỡng tạm dừng rate-limit   [ 85 ] % hạn mức tài khoản                           |
|                                                                                    |
|  [x] Tự động tiếp tục khi tài khoản reset hạn mức rate-limit (+1 phút)             |
+------------------------------------------------------------------------------------+
|                                                          [Hủy]   [Lưu thiết lập]   |
+------------------------------------------------------------------------------------+
```

---

### MOD-26: Quản Lý Đội & Hồ Sơ CLI (Agent Team & Profiles Modal)

#### 1. Mục đích & Vai trò
Thiết lập danh sách các AI CLI cài trên máy (`claude`, `codex`, `agy`, `cursor-agent`, `gemini`), cấu hình model mặc định theo từng bước (viết code vs review), kiểm tra kết nối CLI (*Thử*), và lưu các Đội mẫu (Team Presets).

---

### MOD-27: Xem Toàn Bộ Diff Lượt Chạy / Task (Agent Diff Modal)

#### 1. Mục đích & Vai trò
Giao diện xem diff 2 bảng (side-by-side) hoặc gộp (unified) giữa nhánh tích hợp `cm/<run>/integration` so với nhánh gốc `base_branch`, hoặc diff riêng của một task cụ thể. Hỗ trợ cây tệp bên trái, tìm kiếm tệp và đánh dấu thêm/xóa màu sắc chuẩn Git.

---

### MOD-28: Giao Lại Task & Giao Lại Hàng Loạt (Reassign Task & Bulk Reassign Modal)

#### 1. Mục đích & Vai trò
* **Giao lại đơn lẻ (`ReassignTaskModal`):** Khi một task bị lỗi hoặc cần đổi sang agent chuyên biệt hơn, chọn CLI mới, model mới và timeout riêng cho task đó.
* **Giao lại hàng loạt (`BulkReassignModal`):** Khi nhiều task cùng thất bại (ví dụ CLI hết quota), cho phép chọn lại CLI cho tất cả các task lỗi chỉ bằng một thao tác.

---

### MOD-29: Yêu Cầu Agent Sửa Lại Ngay (Task Feedback Modal)

#### 1. Mục đích & Vai trò
Cho phép người dùng can thiệp trực tiếp vào chu trình làm việc của worker: nhập góp ý/chỉ đạo ngắn (vd "Hãy đổi tên prop từ `discountCode` thành `couponCode`"), app sẽ chuyển góp ý này thành một vòng review cưỡng bức để worker làm lại trong cùng phiên.

---

### MOD-30: Làm Tiếp Lượt Chạy Đã Kết Thúc (Follow-up Modal)

#### 1. Mục đích & Vai trò
Khi một lượt chạy đã merge hoặc đã mở PR, người dùng có thể bấm "Làm tiếp" để nhập các yêu cầu bổ sung (ví dụ feedback từ đồng nghiệp trên PR). Leader sẽ tái sử dụng phiên cũ, giữ nguyên kiến trúc và contract để tạo batch task tiếp theo (`tiếp #n`).

---

### MOD-31: Push & Tạo PR / Gắn PR (Open PR & Attach PR Modal)
* **Stitch Screen Reference:** Screen ID `2da40b878da1409dab0fc2c595663b02` tại Project `14914224436748087443`.

#### 1. Mục đích & Vai trò
* **Push & Tạo PR (`OpenPrModal`):** Tự động soạn tiêu đề và mô tả PR chất lượng cao từ các commit, task và kết quả kiểm tra mà không tốn thêm token AI; đẩy nhánh lên GitHub qua `gh pr create`.
* **Gắn PR (`AttachPrModal`):** Gắn link PR mà lập trình viên đã tạo bằng tay vào lượt chạy để hệ thống theo dõi tiến trình và phục vụ việc xác thực (Verify PR).

---

### MOD-32: Push Bằng AI & Gộp Commit (AI Push & Squash Modal)

#### 1. Mục đích & Vai trò
* **Push bằng AI (`AiPushModal`):** Giao cho một agent chuyên biệt thực hiện việc rebase, tự động giải quyết xung đột mã nguồn khi nhánh gốc thay đổi, chạy lệnh kiểm tra và push lên remote.
* **Gộp commit (`SquashRunModal`):** Gộp toàn bộ các commit nhỏ lẻ của các task trên nhánh tích hợp thành một commit duy nhất mang thông điệp chuẩn mực theo quy ước repo trước khi mở PR.

---

### MOD-33: Chỉnh Sửa Tiêu Đề & Mô Tả Lượt Chạy (Edit Run Modal)

#### 1. Mục đích & Vai trò
Hộp thoại nhanh cho phép chỉnh sửa lại Tiêu đề hiển thị (`title`) và Mô tả yêu cầu chi tiết (`request`) của lượt chạy hiện tại giúp việc quản lý danh sách ở thanh bên trái luôn trực quan, rõ ràng.

---


---

## 5. Quy cách Vòng đời Tab Terminal Dockview & PTY Reattach

Bảng ma trận hành vi giữa tương tác giao diện và tiến trình thực thi tại Rust Backend:

| Thao tác Người dùng trên UI | Trạng thái Tab Dockview | Trạng thái Tiến trình (Rust Backend) | Trạng thái Ring Buffer (RAM) | Ghi chú & Trách nhiệm Kỹ thuật |
| :--- | :--- | :--- | :--- | :--- |
| **Bấm nút [Play] Nhóm** | Tạo mới panel tab qua `dockview.api.addPanel()` | Fork process, gắn PTY, khởi tạo Ring Buffer | Bắt đầu nhận byte stream | Tự động focus vào tab đầu tiên của nhóm. |
| **Chuyển qua lại giữa các tab** | Tab cũ ẩn (hidden), tab mới active | Các tiến trình vẫn chạy độc lập bình thường | Buffer vẫn tiếp tục thu thập dữ liệu ngầm | Kích hoạt `fitAddon.fit()` để căn lại cols/rows của tab đang active. |
| **Nháy đúp vào tên tab thủ công** | Giữ nguyên viewport tab, mở Modal MOD-14 đổi tên | Tiến trình PTY vẫn chạy bình thường | Ring buffer tiếp tục nhận dữ liệu ngầm | Sau khi Lưu, tên tab đổi ngay trên Tab Strip; không ảnh hưởng PID hay lifecycle. |
| **Bấm [◫ Split Dọc] / [⬒ Split Ngang]** | Chuyển layout sang Dual-Pane; chia mảng tabs thành Pane A và Pane B | Giữ nguyên tiến trình; FitAddon trên cả 2 pane tự tính lại cols/rows | Không xáo trộn buffer; tiếp tục nhận stream bình thường | Gửi debounce IPC `pty_resize` cho cả 2 terminal đang active ở 2 pane. |
| **Kéo thanh Resizable Sash** | Cập nhật `splitRatio` realtime (20%–80%); hiển thị pointer overlay | Không can thiệp tiến trình backend | Buffer in-memory tiếp tục lưu bình thường | Khi nhả chuột: FitAddon resize lại cols/rows và gửi IPC `pty_resize`. |
| **Kéo thả Tab sang Pane đối diện** | Di chuyển đối tượng `OpenTabItem` sang mảng tab của Pane đích | Tiến trình PTY vẫn tiếp tục chạy không ngắt quãng | Không mất mát buffer log | Pane nguồn focus tab kế tiếp; Pane đích focus tab vừa nhận. |
| **Đóng tab cuối cùng của Pane B** | Tự động thu gọn (auto-collapse) về Single View; Pane A mở rộng 100% | Tiến trình của tab vừa đóng chuyển sang ngầm | Buffer vẫn tiếp tục lưu in-memory | Không để lại pane rỗng; FitAddon của Pane A tự bung đầy màn hình. |
| **Bấm nút [◻ Single View]** | Toàn bộ tab của Pane B gộp nối tiếp vào cuối Tab Strip của Pane A | Mọi tiến trình PTY vẫn tiếp tục chạy bình thường | Không làm mất dữ liệu log | Giao diện thu về 1 pane đơn giản; tab active của Pane A được focus. |
| **Bấm [x] Đóng thẻ Tab** | Panel tab bị destroy / unmount khỏi DOM | **TIẾN TRÌNH VẪN TIẾP TỤC CHẠY** | **BUFFER VẪN TIẾP TỤC LƯU** | Hiển thị thông báo Toast nhẹ: *"Đã ẩn tab. Lệnh vẫn chạy ngầm"*. |
| **Mở lại lệnh từ Sidebar** | Tạo lại panel tab dockview mới | Tiến trình đang chạy được gắn lại (Reattach) | **Xả ngược (flush) 1-2MB gần nhất** lên xterm | Người dùng xem lại được toàn bộ ngữ cảnh output gần nhất. |
| **Bấm nút [Stop Process] đỏ** | Tab giữ nguyên, hiển thị badge "Stopped" | Gửi SIGTERM / CTRL_C_EVENT; sau 5s gửi SIGKILL | Ngừng nhận stream; giữ nguyên log đã xả | Cập nhật `run_event.ended_at` và `exit_code` vào SQLite. |
| **Mở terminal SSH (SCR-07 / Palette)** | Tạo tab 🌐 mang màu host | Mở (hoặc dùng lại) kết nối SSH của host, mở channel `session` + `pty-req` | Bắt đầu nhận stream như PTY local | `run_event_id = ssh:<uuid>`. Xác thực / host key qua MOD-18, MOD-19. |
| **Đóng tab terminal SSH** | Tab bị unmount | **Channel vẫn mở**, shell ở xa vẫn chạy | Buffer vẫn nhận dữ liệu | Giống terminal local: mở lại thì reattach. |
| **Mạng rớt / server reboot** | Tab giữ nguyên, hiện banner "Mất kết nối" | Kết nối đóng; tự thử lại 3 lần | Giữ log cũ; khi nối lại chèn dòng ngăn cách | Kết nối lại = shell **mới**; chương trình chạy dở ở xa không quay lại. |
| **Dừng terminal SSH (MOD-01)** | Tab hiện "Stopped" | Đóng phiên (EOF) hoặc Ngắt ngay (đóng channel); kết nối dùng chung vẫn sống | Ngừng nhận stream | Hết channel thì kết nối tự đóng sau 60 giây. |
| **Bấm [X] Thoát Ứng dụng** | Toàn bộ UI chuyển sang Overlay MOD-09 | Duyệt toàn bộ process list; Graceful Shutdown | Giải phóng toàn bộ bộ nhớ khi app quit | Hợp đồng vòng đời: Thoát app là dừng triệt để mọi tiến trình con. |

---

## 6. Sơ đồ Luồng Thao tác Trọng yếu (User Journey Flows)

### 6.1. Luồng Khởi chạy Nhóm Lệnh & Quản lý Terminal Tab

```mermaid
sequenceDiagram
    autonumber
    actor User as Người dùng
    participant UI as Frontend (Vue/React + Dockview)
    participant IPC as Tauri v2 IPC Bridge
    participant PM as Process Manager (Rust Tokio)
    participant PTY as Kernel PTY & Child Process
    participant DB as SQLite WAL

    User->>UI: Bấm [▷ Play Group] tại Web Platform Dev
    UI->>DB: Truy vấn danh sách lệnh theo execution_order
    DB-->>UI: [1. db-init, 2. backend-api, 3. frontend-dev]
    UI->>IPC: invoke('start_run_session', { groupId })
    IPC->>PM: Tạo run_session mới & lưu DB
    loop Cho mỗi lệnh theo execution_order
        PM->>PTY: Fork child process (argv hoặc shell)
        PTY-->>PM: Gán PID & File Descriptor PTY
        PM->>PM: Khởi tạo Ring Buffer in-memory (2MB)
        PM-->>IPC: emit('process_started', { cmdId, pid })
        IPC-->>UI: Event process_started
        UI->>UI: dockview.api.addPanel({ id: cmdId, title: name })
        UI->>UI: Gắn xterm.js instance vào panel
        PTY-->>PM: Stream stdout/stderr (ANSI raw bytes)
        PM->>PM: Ghi vào Ring Buffer
        PM-->>IPC: emit('pty_data_chunk', { cmdId, bytes })
        IPC-->>UI: xterm.write(bytes)
    end
```

---

### 6.2. Luồng Khôi phục Dữ liệu An toàn (Restore with Rollback)

```mermaid
sequenceDiagram
    autonumber
    actor User as Người dùng
    participant UI as Restore Wizard UI (MOD-08)
    participant Backend as Tauri Rust Backend
    participant SQLite as SQLite Storage

    User->>UI: Chọn tệp sao lưu .sqlite & xác nhận nguồn tin cậy
    UI->>Backend: invoke('verify_backup_file', { filePath })
    Backend->>Backend: Copy vào thư mục temp
    Backend->>Backend: PRAGMA integrity_check & check schema_version
    Backend-->>UI: Kết quả: Hợp lệ (Verified)
    User->>UI: Bấm [Xác nhận ghi đè & Khôi phục]
    UI->>Backend: invoke('execute_restore_pipeline')
    Backend->>Backend: 1. Tạo bản snapshot dự phòng app.db.bak
    Backend->>Backend: 2. Dừng mềm toàn bộ run_session & child processes
    Backend->>SQLite: 3. Đóng toàn bộ connection pool
    Backend->>Backend: 4. Xóa app.db, app.db-wal, app.db-shm
    Backend->>Backend: 5. Copy tệp sao lưu mới vào vị trí app.db
    Backend->>SQLite: 6. Mở lại kết nối & chạy test query
    alt Mở DB mới thành công
        Backend-->>UI: Thông báo Khôi phục thành công -> Reload State
    else Mở DB mới thất bại / File lỗi
        Backend->>Backend: ROLLBACK: Khôi phục lại app.db.bak
        Backend->>SQLite: Mở lại kết nối cũ
        Backend-->>UI: Báo lỗi & xác nhận đã Rollback an toàn
    end
```

### 6.3. Luồng Mở Terminal SSH

```mermaid
sequenceDiagram
    actor U as Người dùng
    participant UI as Workspace / SCR-07
    participant R as Rust (SshManager)
    participant S as Server
    U->>UI: Bấm [⌨] hoặc Ctrl+Shift+H → chọn host
    UI->>R: ssh_terminal_open(host_id, cols, rows)
    R->>S: TCP + trao đổi khóa
    alt Host key lạ hoặc đã đổi
        R-->>UI: ssh-hostkey-request
        UI->>U: MOD-18
        U->>UI: Tin cậy / Hủy
        UI->>R: ssh_hostkey_respond
    end
    R->>S: agent → khóa → mật khẩu đã lưu (keyring / SQLite)
    alt Cần nhập mật khẩu / OTP
        R-->>UI: ssh-auth-request
        UI->>U: MOD-19
        UI->>R: ssh_auth_respond(answers, remember)
    end
    R->>S: channel session + pty-req + shell
    R-->>UI: TerminalInfo { run_event_id: ssh:… }
    S-->>R: output
    R-->>UI: pty-data (ring buffer + backpressure dùng chung)
```

### 6.4. Luồng Kéo Thả Truyền File

```mermaid
sequenceDiagram
    actor U as Người dùng
    participant A as Files pane nguồn / OS
    participant B as Files pane đích / Terminal SSH
    participant R as Rust (TransferQueue)
    U->>A: Chọn tệp, kéo > 4px
    A->>B: Tô sáng đích, nhãn "Tải lên → host:/path (n tệp)"
    U->>B: Thả (Shift = di chuyển)
    B->>R: transfer_start(sources, dest, mode)
    R-->>B: job_id → ngăn Transfers / status bar ⇅
    R->>R: Quét → tổng số tệp & dung lượng
    loop Từng tệp (3 song song / kết nối)
        alt Đích đã tồn tại
            R-->>B: transfer-conflict → MOD-20
            B->>R: transfer_resolve(action, apply_to_rest)
        end
        R->>R: Ghi .cm-part → rename
        R-->>B: transfer-progress (≤ 4 lần/giây)
    end
    R-->>B: transfer-done → làm mới danh sách đích, toast
    opt Đích là terminal SSH
        B->>B: Chèn đường dẫn ở xa (đã quote) vào dòng lệnh
    end
```

---

## 7. Hệ thống Design Tokens & Hướng dẫn Triển khai Giao diện

### 7.1. Bảng Màu Tiêu Chuẩn (Color Palette & Tokens)

Hệ màu tối ưu cho Dark Theme với phong cách kỹ thuật cao cấp:

```css
:root {
  /* Màu Thương hiệu & Điểm nhấn Chính (Primary Brand & Accents) */
  --primary: #744791;              /* Màu chủ đạo chính (Royal Purple/Violet) */
  --primary-hover: #8956aa;        /* Hover sáng hơn cho button/link */
  --primary-active: #5f3977;       /* Trạng thái pressed / active */
  --primary-subtle: rgba(116, 71, 145, 0.15); /* Nền mờ cho item được chọn, active tab */
  --primary-glow: rgba(116, 71, 145, 0.35);   /* Hiệu ứng focus ring / glow */

  /* Nền và Bề mặt (Dark Theme Canvas) */
  --bg-app-base: #0f1117;          /* Nền ngoài cùng của app shell */
  --bg-sidebar: #141721;           /* Nền thanh điều hướng phụ */
  --bg-surface: #1a1e2b;           /* Nền card, dockview tab container */
  --bg-surface-hover: #23283a;     /* Trạng thái hover của item */
  --bg-terminal: #0b0d13;          /* Nền đen sâu chuẩn cho xterm viewport */

  /* Đường viền & Phân tách (Borders & Dividers) */
  --border-subtle: #242a3e;        /* Đường viền nhẹ ngăn cách panel */
  --border-focus: #744791;         /* Viền khi focus / active tab (đồng bộ theo Primary) */

  /* Chữ & Biểu tượng (Typography) */
  --text-primary: #f1f5f9;         /* Chữ sáng chính (Slate 100) */
  --text-secondary: #94a3b8;       /* Chữ chú thích, nhãn phụ (Slate 400) */
  --text-muted: #64748b;           /* Chữ mờ, phím tắt (Slate 500) */

  /* Trạng thái Tiến trình (Semantic Process States) */
  --status-idle: #64748b;          /* Chưa chạy: Slate */
  --status-running: #10b981;       /* Đang chạy: Emerald 500 */
  --status-starting: #f59e0b;      /* Đang khởi tạo: Amber 500 */
  --status-success: #06b6d4;       /* Thành công: Cyan 500 */
  --status-failed: #ef4444;        /* Lỗi / Crash: Rose 500 */
  --status-warning: #f97316;       /* Cảnh báo / Untrusted: Orange 500 */

  /* Phông chữ Kỹ thuật */
  --font-sans: 'Inter', -apple-system, BlinkMacSystemFont, sans-serif;
  --font-mono: 'JetBrains Mono', 'Fira Code', Menlo, Consolas, monospace;
}
```

### 7.2. Danh mục Phím Tắt Toàn Cục (Global Keyboard Shortcuts)

> **Lưu ý:** Đây là phím **mặc định**. Người dùng có thể đổi tại SCR-05 → tab Phím Tắt (mục 3). Khi triển khai, bảng này phải khớp với registry `src/keybindings/registry.ts` (xem SCR-05 mục 3.8 về các dòng hiện không có trong code).

| Phím tắt | Tác vụ (Action) | Phạm vi áp dụng |
| :--- | :--- | :--- |
| `Ctrl + K` / `Cmd + K` | Mở Command Palette tìm kiếm nhanh lệnh / nhóm / template | Toàn bộ ứng dụng |
| `Ctrl + 1` .. `Ctrl + 6` | Chuyển nhanh giữa 6 màn hình chính (`/workspace`, `/commands`, `/templates`, `/groups`, `/history`, `/settings`) | Toàn bộ ứng dụng |
| `Ctrl + \` / `Cmd + \` | Bật / Tắt nhanh Split View (Split Right) | Màn hình Workspace (SCR-01) |
| `Ctrl + Shift + \` | Đổi hướng chia đôi Dọc ⇄ Ngang (Toggle Horizontal / Vertical Split) | Màn hình Workspace (SCR-01) |
| `Ctrl + Alt + Left / Right` | Chuyển focus giữa Khung Trái (Pane A) và Khung Phải (Pane B) | Màn hình Workspace (SCR-01) |
| `Ctrl + Alt + Up / Down` | Chuyển focus giữa Khung Trên (Pane A) và Khung Dưới (Pane B) | Màn hình Workspace (SCR-01) |
| `Ctrl + Alt + M` | Chuyển tab đang active sang Pane đối diện (Move to Opposite Pane) | Màn hình Workspace (SCR-01) |
| `Ctrl + Alt + R` | Đặt lại tỉ lệ chia đôi về trạng thái cân bằng chuẩn 50:50 | Màn hình Workspace (SCR-01) |
| `Ctrl + N` | Mở terminal mới vào khung đang focus, cùng thư mục làm việc (cwd do shell báo qua OSC 633 `P;Cwd`) với terminal đang active; thư mục không còn tồn tại thì dùng thư mục mặc định | Màn hình Workspace (kể cả khi đang gõ trong terminal) |
| `Ctrl + W` | Ẩn tab Terminal hiện tại (không dừng process) | Màn hình Workspace |
| `Ctrl + Shift + W` | Dừng tiến trình hiện tại và đóng tab | Màn hình Workspace |
| `Ctrl + Shift + C` | Sao chép vùng chọn trong xterm.js | Tab Terminal |
| `Ctrl + Shift + V` | Dán văn bản vào xterm.js (gửi stdin tới PTY) | Tab Terminal |
| `Ctrl + R` | Khởi động lại (Restart) lệnh của tab hiện hành | Tab Terminal |
| `Ctrl + Shift + S` | Mở màn hình Cài đặt & Sao lưu | Toàn bộ ứng dụng |
| `Ctrl + 7` | Đi đến Máy chủ SSH (`/servers`) | Toàn bộ ứng dụng |
| `Ctrl + Shift + H` | Kết nối SSH nhanh (Palette lọc host) | Toàn bộ ứng dụng |
| `Ctrl + Shift + J` | Mở / đóng ngăn Transfers | Toàn bộ ứng dụng |
| `Ctrl + Shift + E` | Mở Files pane theo ngữ cảnh (host + cwd của terminal đang focus) | Màn hình Workspace |
| `F2` / `F5` / `Delete` / `Ctrl+Shift+N` / `Ctrl+H` | Đổi tên / Làm mới / Xóa / Tạo thư mục / Hiện file ẩn | Files pane |
| `Esc` | Đóng bất kỳ Modal hoặc Drawer đang mở | Modal / Overlay |
| `Nháy đúp tab (Double Click)` | Mở modal MOD-14 đổi tên terminal (chỉ áp dụng cho tab mở thủ công) | Header Tab Strip |

---

## 8. Đối chiếu Tiêu chí Nghiệm thu (UI Definition of Done)

- [x] Đầy đủ 6 màn hình chức năng chính khớp 100% với kiến trúc `plan.md` và tiêu chí `checklist.md` (bao gồm SCR-06 Command Templates).
- [x] Thể hiện trực quan nguyên tắc cốt lõi: Đóng tab ≠ Dừng tiến trình; chỉ dừng khi bấm nút Stop hoặc thoát app.
- [x] Có giao diện chi tiết phân biệt `is_shell` (Direct Argv vs Shell).
- [x] Thể hiện quản lý `execution_order` bằng danh sách có thể sắp xếp trực quan.
- [x] Đặc tả giao diện SOẠN và CHẠY Command Template (SCR-06, MOD-10, MOD-11) với Form động, xem trước live preview, preset và bảo vệ tham số Secret.
- [x] Thiết kế tương tác nháy đúp đổi tên tab terminal thủ công (MOD-14: Rename Manual Terminal Modal) cho phép tùy biến nhãn tab trong phiên làm việc mà không ảnh hưởng tiến trình PTY ngầm.
- [x] Đặc tả hoàn chỉnh **Chế độ Split View Terminal Mode trong SCR-01 (chia đôi màn hình n tab PTY)**: hỗ trợ chia dọc (Left-Right) và chia ngang (Top-Bottom), thanh phân cách điều chỉnh kích thước Resizable Sash với giới hạn an toàn min-width/height, Dual Tab Strips độc lập, kéo thả tab liên khung (Cross-Pane Drag & Drop), tự động thu gọn (Auto-Collapse on Empty) và cơ chế ResizeObserver + debounce IPC `pty_resize` độc lập cho từng terminal.
- [x] Mô hình hóa quy trình Sao lưu (VACUUM INTO) và Khôi phục 7 bước kèm Rollback an toàn.
- [x] Thiết kế cảnh báo an toàn cho vùng tin cậy (Trusted Zone) và kiểm soát quyền đặc quyền.
- [x] Tích hợp chuẩn thiết kế xterm.js và Dockview cho trải nghiệm PTY chân thực.
- [ ] SSH (SCR-07, MOD-17/18/19): host profile trong SQLite, lưu mật khẩu tùy chọn (không lưu / OS keyring / SQLite mã hóa AES-GCM với khóa không theo bản sao lưu), xác minh host key TOFU chặn cứng khi khóa đổi, terminal SSH dùng chung ring buffer / reattach / tiling với terminal local, banner mất kết nối và kết nối lại.
- [ ] Kéo thả truyền file (SCR-08, MOD-20, ngăn Transfers): Files pane là loại tab trong tiling; kéo giữa local ↔ server ↔ server, từ OS vào, thả vào terminal SSH; ghi qua `.cm-part`; xử lý xung đột; tiến trình và hủy từng tệp.
- [ ] Trang chỉnh sửa phím tắt kiểu VS Code (SCR-05 tab Phím Tắt + MOD-16): registry + dispatcher duy nhất, chỉ lưu override vào `app_setting.keybindings`, phát hiện xung đột, bỏ qua sự kiện IME, nhãn gợi ý phím động, Xuất/Nhập JSON.

