<img src="assets/ramguard-256.png" width="96">

# RamGuard

Ứng dụng một file `.exe` duy nhất giúp giảm RAM và CPU cho **Zalo**, **Discord**, các **AI app** thu xuống khay và launcher nền khi chơi game trên Windows 10/11.

- Không cần quyền Admin, không có cửa sổ console; RamGuard tự dọn RAM của chính nó mỗi phút (~5–10 MB).
- Chỉ gọi API có sẵn của Windows (`windows-sys`, `windows`, `serde_json`). Không kết nối mạng (trừ khi dùng tính năng AI tự quản lý qua Antigravity CLI trên máy).

## Cách dùng

- Nhấp đúp **`ramguard.exe`** → mọi tính năng được bật sẵn, ứng dụng chạy ngầm dưới khay hệ thống (biểu tượng cạnh đồng hồ) và mở **bảng theo dõi**.
- Đóng bảng (**X**) thì RamGuard vẫn chạy ngầm dưới khay; bấm vào biểu tượng dưới khay hoặc mở lại `ramguard.exe` để hiện lại bảng.
- Chuột phải vào biểu tượng dưới khay: **Mở bảng theo dõi**, **Tạm dừng** (tạm trả mọi app về bình thường), hoặc **Thoát RamGuard (trả app về bình thường)**.
- **Khởi động cùng Windows:** tick ô **Khởi động cùng Windows** ngay trong bảng theo dõi (khi mở máy sẽ tự chạy ẩn dưới khay).

> Windows SmartScreen có thể cảnh báo vì file chưa ký số. Bấm **More info → Run anyway**, hoặc tự build từ mã nguồn bên dưới.

## Bảng theo dõi

- **RAM máy & thống kê:** phần trăm và dung lượng RAM vật lý đang dùng, tổng MB **đã giải phóng** kèm số lần trim kể từ lúc mở, thời gian chạy.
- **Danh sách ứng dụng:** các app đang theo dõi kèm **Loại** (`Chat`, `AI`, `Launcher`, `AI (đề xuất)`), **Trạng thái** (`Đang dùng`, `Đang gọi voice`, `Chạy nền - đã giảm`, `Thu xuống khay - đã giảm`, `Tạm dừng`, ...), mức **RAM** hiện tại (MB) và số tiến trình.
- **Cài đặt:** bật/tắt từng tính năng (*Giảm RAM app nền*, *Efficiency mode*, *Giữ bình thường khi đang gọi voice*, *Chế độ chơi game*, *Giảm RAM AI app khi bấm X*, *AI tự quản lý*, *Khởi động cùng Windows*), chỉnh *Giới hạn RAM mỗi app nền* (mặc định `300` MB, `0` = tắt), *Chỉ trim theo nhịp khi RAM máy ≥ (%)* (mặc định `80`%, `0` = luôn trim), và nút **Tạm dừng / Tiếp tục**. Mọi thay đổi áp dụng ngay và được lưu tại `%APPDATA%\RamGuard\settings.json`.
- **Trạng thái AI:** cho biết AI đang tắt, chưa cài `agy`, đang hỏi AI hay kết quả điều chỉnh gần nhất.
- **Nhật ký:** 300 dòng hoạt động gần nhất (số MB trước/sau mỗi lần trim, chuyển chế độ, vào/thoát game, quyết định của AI).

## Cách hoạt động

| App đang... | RamGuard làm gì |
|---|---|
| **Chạy nền** (bạn không dùng cửa sổ đó) | Hạ ưu tiên bộ nhớ xuống thấp, bật Efficiency mode. (Ưu tiên CPU chỉ bị hạ khi đang chơi game.) Trim RAM khi xuống nền và 5 phút một lần **chỉ khi máy đã dùng từ 80% RAM trở lên**, hoặc **khi riêng app nền đó vượt 300 MB** (đổi được trong Cài đặt; `0` = tắt) |
| **Đang gọi voice / phát âm thanh** (Discord, Zalo) | Trả về bình thường **ngay** khi có âm thanh (đầu cuộc gọi không bị rè); chỉ hạ lại sau khi im lặng khoảng 6 giây |
| **Được mở lên dùng** | Trả về bình thường ngay (trong vòng 3 giây) |
| **Lúc vừa mở `ramguard.exe`** | Chạy ngay lượt giảm RAM đầu tiên (hạ ưu tiên bộ nhớ + trim RAM cho app đang chạy nền / đã thu xuống khay), ghi số MB trước/sau vào nhật ký |
| **Tạm dừng hoặc Thoát** (từ menu khay, đăng xuất, tắt máy) | Trả mọi app về trạng thái bình thường hoàn toàn |

Lưu ý: "trim" chỉ đẩy các trang nhớ ít dùng ra ngay lúc đó. Phần mang lại lợi ích thật là **ưu tiên bộ nhớ thấp**: khi máy thiếu RAM, Windows sẽ lấy lại RAM từ Zalo/Discord trước thay vì lấy của game hay trình duyệt. Bản thân RamGuard cũng tự trim bộ nhớ của chính mình sau khi khởi động và mỗi phút một lần (~5–10 MB).

## Chế độ chơi game (Liên Minh Huyền Thoại, FC Online)

Khi `League of Legends.exe` hoặc `fczf.exe` (FC Online) đang chạy, RamGuard:
- trim RAM của Zalo/Discord đang chạy nền **ngay**, không chờ máy dùng tới 80% RAM;
- hạ ưu tiên CPU của chúng xuống *Below normal* (chỉ trong lúc chơi game);
- siết thêm các launcher hay chạy nền: Steam (`steamwebhelper.exe`), Epic Games;
- vẫn giữ bình thường Discord nếu bạn đang **gọi voice** khi chơi;
- khi tắt game, trả các launcher trên về bình thường.

**An toàn với anti-cheat:** RamGuard **không bao giờ** mở hay chỉnh tiến trình game, launcher (Riot Client, LeagueClient, Garena, FC launcher) hay anti-cheat (Vanguard, XIGNCODE3, Nexon Game Security). Nó chỉ đọc *tên* tiến trình để biết game đang chạy. Các tên này nằm trong danh sách cấm cứng: kể cả khi bạn tự thêm vào `--apps`, RamGuard cũng bỏ qua.

Mức cải thiện phụ thuộc cấu hình máy: rõ nhất trên máy 8 GB RAM hoặc CPU 4 nhân khi Discord/Zalo/Steam đang chiếm tài nguyên. Trên máy mạnh, lợi ích chủ yếu là **ít bị khựng** hơn chứ không tăng FPS trung bình nhiều.

## AI app thu xuống khay (Claude, Gemini, Antigravity)

Các ứng dụng AI trên desktop (`claude.exe`, `gemini.exe`, `antigravity.exe`) thường không thoát hẳn khi bấm nút **X** mà ẩn xuống khay hệ thống và giữ 0,3–2 GB RAM.

- Khi không còn cửa sổ nào của app đang hiện (và không phát âm thanh) trong 3 lượt liên tiếp, RamGuard **chỉ hạ ưu tiên bộ nhớ** và **trim RAM** một lần (bỏ qua ngưỡng 80% RAM máy; nếu sau đó vẫn phình vượt giới hạn MB mỗi app thì mới trim tiếp).
- **Không đóng hay tắt (kill) app**, **không bật Efficiency mode** và **không hạ ưu tiên CPU** (kể cả khi đang chơi game). RamGuard cũng phân biệt đường dẫn bản desktop với công cụ dòng lệnh cùng tên để các phiên agent chạy nền như Claude Code giữ nguyên tốc độ.
- Khi bạn mở lại cửa sổ app (hoặc khi tạm dừng / thoát RamGuard), ưu tiên bộ nhớ được trả về bình thường ngay.

## AI tự quản lý (Antigravity)

Tính năng này **bật sẵn mặc định** khi máy có cài và đăng nhập Antigravity CLI (`agy`). Nếu chưa cài `agy`, RamGuard tự bỏ qua và báo trong bảng theo dõi; bạn có thể tắt bất cứ lúc nào bằng ô tick **AI tự quản lý (Antigravity)** trong phần Cài đặt.

- Lúc mở (sau 20 giây), mỗi 30 phút và mỗi khi vào game, RamGuard hỏi AI một lần. Mỗi lần mất khoảng 15 giây, chạy trên luồng riêng nên **vòng theo dõi 3 giây không bao giờ phải chờ AI**.
- **Dữ liệu gửi đi** (qua máy chủ của Antigravity): tên tối đa 15 app nền nặng nhất kèm số MB RAM, % RAM máy, game đang chạy, cấu hình hiện tại. Không gửi gì khác.
- **AI chỉ được phép:** thêm tối đa 3 app nền mỗi lần (tối đa 5 app cả phiên) vào danh sách siết, đổi ngưỡng trim trong khoảng 60–95%, bật/tắt Efficiency mode. Mọi thay đổi và lý do (tiếng Việt) được ghi vào nhật ký và chỉ có hiệu lực trong phiên đang chạy.
- **Lớp bảo vệ:** AI chỉ được chọn trong danh sách ứng viên RamGuard đã lọc sẵn, không có game, launcher, anti-cheat, app hệ thống, bảo mật hay driver. Kết quả được kiểm tra lại trước khi áp dụng. `agy` chạy ở chế độ chỉ đọc, sandbox, trong thư mục trống, tự ngắt sau 150 giây, và bị đóng theo cả cây tiến trình khi RamGuard thoát.
- Khi thoát, các app do AI thêm được trả về bình thường hoàn toàn.

## An toàn khi máy quá tải

RamGuard được thiết kế theo nguyên tắc **có trục trặc thì để app ở trạng thái bình thường**:
- RamGuard tự đặt ưu tiên CPU *Above normal* (nó ngủ gần như suốt nên không tốn CPU), để khi máy chạy 100% CPU vẫn kịp trả Discord/Zalo về bình thường lúc bạn mở lên.
- Việc đọc âm thanh chạy trên luồng riêng. Nếu dịch vụ âm thanh Windows bị treo, vòng theo dõi vẫn chạy, và mọi app được coi như **đang gọi** (giữ bình thường) cho tới khi đọc lại được.
- Đọc danh sách tiến trình hay mức RAM bị lỗi (máy cạn bộ nhớ): bỏ qua lượt đó, không trim.
- Không hạ ưu tiên CPU ngoài lúc chơi game, vì đó là thứ dễ làm app giật nhất khi máy 100% CPU.
- Khi chạy ở chế độ dòng lệnh có gắn console, tự tắt QuickEdit để lỡ bấm chuột vào cửa sổ không làm đứng tiến trình.

Nếu RamGuard bị tắt ngang (Task Manager, máy treo), app có thể còn ở Efficiency mode: mở lại `ramguard.exe` hoặc chạy `ramguard.exe --restore`.

## Dòng lệnh (nâng cao)

Mọi tham số dòng lệnh cũ vẫn hoạt động khi gọi từ `cmd` hoặc PowerShell (RamGuard sẽ gắn vào console hiện tại; nhấn `Ctrl+C` để dừng chế độ dòng lệnh):

```powershell
.\ramguard.exe --once                                    # hạ ưu tiên bộ nhớ + trim 1 lần rồi thoát (không bật Efficiency mode)
.\ramguard.exe --restore                                 # trả mọi app về bình thường ngay
.\ramguard.exe --help                                    # xem tất cả tùy chọn
.\ramguard.exe --cap-mb 400 --trim-above 75              # chạy theo dõi trên console với ngưỡng tùy chỉnh
.\ramguard.exe --no-eco --full-restore                   # không bật Efficiency mode; trả hết về bình thường khi nhấn Ctrl+C
.\ramguard.exe --games "league of legends.exe,fczf.exe,valorant-win64-shipping.exe"
.\ramguard.exe --game-apps "steamwebhelper.exe,spotify.exe"
.\ramguard.exe --no-game-mode
.\ramguard.exe --tray-apps "claude.exe,gemini.exe"       # truyền "" để tắt tính năng AI app thu xuống khay
.\ramguard.exe --ai --ai-every 900 --ai-model gemini-4-neon-low
```

Hai file `.bat` đi kèm vẫn dùng được:
- **`RamGuard-1-lan.bat`** (`ramguard.exe --once`): giảm RAM một lần rồi tự đóng, không chạy ngầm (hiệu lực ưu tiên bộ nhớ thấp giữ tới khi bạn tắt/mở lại Zalo, Discord).
- **`RamGuard-chay-an.bat`** (`ramguard.exe --an`): mở RamGuard chạy ẩn thẳng dưới khay hệ thống mà không hiện bảng theo dõi lúc khởi động.

## Build từ mã nguồn

Cần môi trường Rust **MSYS2 UCRT64** trên Windows (`pacman -S mingw-w64-ucrt-x86_64-rust mingw-w64-ucrt-x86_64-toolchain`, thêm `C:\msys64\ucrt64\bin` vào `PATH`):

```powershell
cargo build --release
```

File chạy nằm ở `target\release\ramguard.exe`. Trong lúc build, `build.rs` tự động gọi `windres` để nhúng biểu tượng (`assets/ramguard.ico`) và manifest giao diện/HiDPI (`assets/ramguard.manifest`) vào file `.exe`.

Muốn tạo lại bộ biểu tượng và logo (`assets/ramguard.ico`, `assets/ramguard-256.png` — chỉ dùng thư viện chuẩn Python 3):

```powershell
python tools/make_icon.py
```
