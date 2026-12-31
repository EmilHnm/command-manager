# Kế hoạch: tách PTY ra tiến trình `pty-host` (hướng B)

Mục tiêu: cập nhật/khởi động lại app (cả frontend lẫn Rust) mà **các terminal đang chạy vẫn sống**, và app mới gắn lại được với đúng trạng thái.

Trạng thái: **bản nháp chờ duyệt** — chưa có code.

## 1. Hiện trạng (đã đọc code)

- Mọi PTY nằm trong tiến trình Tauri: `PtySession` (master + ring buffer), `ProcessManager` (`Live`), thread đọc `pump_reader_with_tracker`, `ShellTracker` (OSC 633 → lịch sử), thread `child.wait()`.
- Ranh giới sạch đã có sẵn:
  - `pty::terminal_io::TerminalIo` (write / resize / snapshot / buffer_len / stop): IPC chỉ nói chuyện qua trait này, cả local lẫn SSH.
  - `pty::backpressure::IpcPipe`: kênh đưa byte từ reader sang emitter ở `lib.rs` (coalesce theo terminal).
  - `process::manager::Live`: sổ đăng ký terminal đang chạy.
- 4 chỗ spawn cục bộ: `spawn::spawn`, `spawn::spawn_argv`, `spawn::spawn_interactive` (3 hàm trong `process/spawn.rs`), được gọi từ `ipc/commands.rs` (3 chỗ) và `ipc/ssh.rs` (`ssh` hệ thống, 2 chỗ).
- Đóng app = `app/shutdown.rs` dừng toàn bộ tiến trình. `docs/plan.md` ghi đây là hợp đồng vòng đời.
- Linux: `platform::register_process` đưa mỗi con vào systemd scope riêng + ưu tiên OOM. Windows: Job Object `KILL_ON_JOB_CLOSE`.
- SSH tích hợp (russh) sống trong tiến trình app; không đi qua PTY cục bộ.

## 2. Kiến trúc đích

```
┌────────────┐  IPC (socket/pipe)   ┌─────────────────────────────┐
│ command-   │◄────────────────────►│ cm-pty-host (daemon)         │
│ manager    │  tạo/ghi/resize/     │  PtySession + ring buffer    │
│ (Tauri)    │  attach/stop/list    │  ShellTracker (OSC 633)      │
│            │◄── luồng byte ───────│  child.wait → exit code      │
└────────────┘                      │  hàng đợi lịch sử chưa giao  │
                                    └─────────────────────────────┘
```

- `cm-pty-host`: binary thứ hai trong cùng crate (`src/bin/pty_host.rs`), không phụ thuộc Tauri/GTK. Dùng lại `pty::*` và `process::platform::*`.
- App giữ `HostedTerminal: TerminalIo` thay cho `PtySession` ở `Live.pty`. Phần còn lại của IPC (`pty_write`, `pty_resize`, `pty_reattach`, `process_stop`) không đổi.
- Daemon ghi nhớ `run_event_id`, `command_id`, `session_id`, `group_id`, `shell_kind`, `history_level`, pid để app mới dựng lại `Live`.

## 3. Giao thức

- Kênh: Unix domain socket (`$XDG_RUNTIME_DIR/command-manager/pty-host.sock`, quyền 0600, kiểm `SO_PEERCRED` cùng uid) trên Linux/macOS; named pipe có DACL chủ sở hữu trên Windows.
- Khung: độ dài (u32) + `postcard`/`bincode` hoặc JSON; byte PTY gửi nhị phân, không base64.
- Bắt tay: `Hello { protocol: u32, app_version }` ↔ `Welcome { protocol, host_version, host_id }`.
- Lệnh: `Spawn{kind, argv|shell, cols, rows, buffer_bytes, env, cwd, ids…}`, `Write`, `Resize`, `Snapshot`, `Stop{force}`, `List`, `Subscribe{run_event_id, from_offset}`, `Ping`.
- Sự kiện từ daemon: `Output{run_event_id, seq, bytes}`, `Exited{run_event_id, code}`, `History{run_event_id, record}`.
- **Chống mất/trùng byte khi gắn lại:** mỗi terminal có bộ đếm byte tuyệt đối (`seq` = offset). `Subscribe{from_offset}` phát lại từ ring buffer đúng chỗ app đã nhận; backpressure như hiện tại (daemon chặn reader khi app chậm, không rơi byte).
- Tương thích phiên bản: `protocol` tăng khi đổi giao thức; app mới giao tiếp được với host cũ trong cửa sổ `N-1`, ngoài đó thì chạy host mới song song và để host cũ "thoái dần" (xem §6).

## 4. Vòng đời (cần quyết định — xem §8)

- Khởi động app: kết nối socket; nếu chưa có host thì spawn `cm-pty-host` tách khỏi app (`setsid`/`DETACHED_PROCESS`), chờ socket sẵn sàng.
- Gắn lại: `List` → dựng lại `Live` cho mỗi terminal → frontend gọi `listProcesses` + `pty_reattach` như hiện nay.
- Lịch sử: `ShellTracker` chạy trong host; bản ghi chưa giao được xếp hàng và giao khi app kết nối lại (app ghi DB, host không đụng SQLite).
- Thoát:
  - "Thoát và dừng hết": app gửi `Stop` mọi terminal rồi báo host tự thoát (hành vi cũ).
  - "Thoát, giữ terminal" / "Cập nhật và khởi động lại": app đóng, host vẫn chạy.
- Host tự thoát khi không còn terminal nào và không có app kết nối sau N phút.
- systemd scope/OOM, Job Object: do **host** đăng ký, không phải app.

## 5. Lộ trình triển khai

1. **Giai đoạn 0 — trích tách, chưa đổi hành vi.** Đưa `spawn*` + `pump` + tracker vào một module `ptyhost::core` dùng được từ cả app (in-process) lẫn binary mới. Thêm trait `TerminalBackend` để app chọn in-process hay hosted. Test hiện có phải qua nguyên vẹn.
2. **Giai đoạn 1 — giao thức + binary host.** `protocol.rs` (khung, mã hóa, phiên bản), `src/bin/pty_host.rs`, `HostedTerminal`. Test: spawn/ghi/resize/exit, cắt gói tại mọi byte, `from_offset`, client rớt giữa chừng, nhiều client.
3. **Giai đoạn 2 — nối vào app (cờ tính năng).** Cài đặt ẩn `pty_host_enabled` (mặc định tắt). Kết nối/spawn host lúc khởi động, thay `spawn*` bằng `Spawn` qua IPC, chuyển `IpcPipe` thành nguồn từ socket. Giữ lịch sử, trạng thái exit, `process_stop`.
4. **Giai đoạn 3 — gắn lại sau khi khởi động.** `List` + dựng `Live`, đồng bộ `command_id/session_id` với DB (`sessions`, `run_event`), xử lý terminal đã kết thúc trong lúc app tắt. Frontend: khôi phục cây tiling/tab từ danh sách terminal (hiện chỉ nằm trong bộ nhớ webview; lưu vào DB).
5. **Giai đoạn 4 — vòng đời và UI.** Menu "Thoát và dừng hết" / "Thoát, giữ terminal"; nút "Cập nhật và khởi động lại"; thông báo khi phát hiện host phiên bản lệch; dọn host mồ côi.
6. **Giai đoạn 5 — SSH.** Terminal russh vẫn thuộc app (mất khi tắt app). Làm sau: đưa phiên SSH tích hợp vào host (host giữ kết nối) hoặc chỉ giữ `ssh` hệ thống (đã là PTY cục bộ nên được hưởng ngay).
7. **Giai đoạn 6 — Windows/macOS.** Named pipe, ConPTY trong host, Job Object. Làm sau khi Linux ổn.

## 6. Rủi ro và cách xử lý

| Rủi ro | Xử lý |
|---|---|
| Host và app lệch phiên bản giao thức | `Hello/Welcome` có số phiên bản; host "thoái dần": không nhận terminal mới, tự thoát khi hết terminal; app mới mở host mới song song |
| Mất byte khi gắn lại | `seq` tuyệt đối + `Subscribe{from_offset}`; test ngẫu nhiên bằng cách ngắt client giữa dòng |
| Bảo mật (host nhận lệnh chạy tiến trình) | Socket 0600 trong thư mục runtime của user, kiểm uid; named pipe chỉ cho chủ sở hữu; không nghe TCP |
| Terminal mồ côi tốn tài nguyên | Hết hạn không client; liệt kê trong UI; lệnh "dừng hết" |
| `register_process`/systemd scope, OOM | Chuyển sang host; kiểm tra cgroup khi host sống qua phiên đăng nhập |
| Hiệu năng (thêm một bước IPC) | Nhị phân, coalesce theo lô như `lib.rs` hiện nay; đo trước/sau với TUI nặng (htop, agy) |
| Lịch sử trùng/mất khi app chết | Hàng đợi bản ghi có `id` tăng dần; app xác nhận (ack) sau khi ghi DB |
| Khôi phục bố cục khi terminal đã đóng trong lúc app tắt | Hiển thị tab "đã kết thúc" với exit code + buffer còn lại |

## 7. Kiểm thử

- Đơn vị: khung giao thức (cắt tại mọi byte), `seq`/`from_offset`, tracker trong host.
- Tích hợp (không GUI): chạy host thật + client giả: `echo`, TUI giả, `sleep` bị `Stop`, kill client rồi nối lại và kiểm tra không mất/trùng byte.
- Đầu-cuối thủ công trên bản build: mở `htop` + `agy`, "Cập nhật và khởi động lại", xác nhận cả hai vẫn chạy và màn hình đúng.

## 8. Cần quyết định trước khi bắt đầu

1. **Đóng cửa sổ mặc định làm gì?** (a) Dừng hết như hiện nay, chỉ có tuỳ chọn riêng "Cập nhật và khởi động lại" giữ terminal; hay (b) giữ terminal sống mặc định (giống tmux)? Khuyến nghị: (a), vì khớp hợp đồng cũ và tránh tiến trình mồ côi bất ngờ.
2. **Phạm vi nền tảng đợt đầu:** Linux trước (khuyến nghị), hay Linux + Windows cùng lúc?
3. **SSH tích hợp (russh):** chưa giữ qua khởi động lại ở đợt đầu (khuyến nghị), hay đưa vào host ngay?
4. **Định dạng khung:** JSON (dễ gỡ lỗi) hay nhị phân postcard (nhanh hơn)? Khuyến nghị: nhị phân cho luồng byte, JSON cho điều khiển.

## Đóng gói

- `cm-pty-host` được đóng gói như sidecar Tauri (`bundle.externalBin`), khai báo trong `src-tauri/tauri.sidecar.conf.json` và chỉ được nạp bởi `pnpm tauri:build` (qua `--config`). Cấu hình chính không có externalBin để `cargo check/clippy/test --features desktop` chạy được trên bản checkout mới (tauri-build bắt buộc file sidecar phải tồn tại và còn sao chép nó đè lên `target/<profile>/cm-pty-host`).
- `scripts/build-pty-host.mjs [--release]` build host và chép vào `src-tauri/binaries/cm-pty-host-<triple>[.exe]` (git-ignore). `tauri:build` gọi bản `--release`, `tauri:dev` gọi bản debug (dev tìm host ở `target/debug/`).
- Bản cài: `usr/bin/command-manager` và `usr/bin/cm-pty-host` cạnh nhau, khớp `find_host_binary_from`.
- `Cargo.toml` cần `default-run = "command-manager"`, nếu không Tauri không xác định được binary chính khi có thêm bin thứ hai.
- Windows: chưa kiểm thử (script và cấu hình xử lý `.exe`; Tauri tự thêm `.exe`).
