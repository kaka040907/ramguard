# RamGuard

Giảm RAM và CPU cho **Zalo** và **Discord** khi chúng chạy nền trên Windows 10/11.

- Không kết nối mạng, không ghi file, không cần quyền Admin (trừ khi bạn tự bật `--ai`, xem bên dưới).
- Chỉ dùng API có sẵn của Windows. Toàn bộ mã nằm trong `src/main.rs` (~1400 dòng).
- Thư viện: `windows-sys`, `windows` (của Microsoft) và `serde_json` (đọc kết quả AI).

## Cách hoạt động

| App đang... | RamGuard làm gì |
|---|---|
| **Chạy nền** (bạn không dùng cửa sổ đó) | Ưu tiên bộ nhớ thấp, bật Efficiency mode. (Ưu tiên CPU chỉ bị hạ khi đang chơi game.) Trim RAM khi xuống nền và 5 phút một lần **chỉ khi máy đã dùng từ 80% RAM trở lên** (đổi bằng `--trim-above N`), hoặc **khi riêng app nền đó vượt 300 MB** (đổi bằng `--cap-mb N`, `0` = tắt) |
| **Đang gọi voice / phát âm thanh** (Discord, Zalo) | Trả về bình thường **ngay** khi có âm thanh (đầu cuộc gọi không bị rè); chỉ hạ lại sau khi im lặng khoảng 6 giây |
| **Được mở lên dùng** | Trả về bình thường ngay (trong vòng 3 giây) |
| **Lúc vừa mở `ramguard.exe`** | Tự chạy luôn lượt "chạy 1 lần": hạ ưu tiên bộ nhớ + trim RAM ngay, in số MB trước/sau |
| RamGuard bị tắt (Ctrl+C hoặc nút X) | Tắt Efficiency mode, trả ưu tiên CPU về bình thường; app chạy nền **vẫn giữ ưu tiên bộ nhớ thấp** (giống sau khi chạy 1 lần). Muốn trả hết về bình thường: thêm `--full-restore` |

## Chế độ chơi game (Liên Minh Huyền Thoại, FC Online)

Khi `League of Legends.exe` hoặc `fczf.exe` (FC Online) đang chạy, RamGuard:
- trim RAM của Zalo/Discord đang chạy nền **ngay**, không chờ máy dùng tới 80% RAM;
- hạ ưu tiên CPU của chúng xuống Below normal (chỉ trong lúc chơi game);
- siết thêm các launcher hay chạy nền: Steam (`steamwebhelper.exe`), Epic Games;
- vẫn giữ bình thường Discord nếu bạn đang **gọi voice** khi chơi;
- khi tắt game, trả các launcher trên về bình thường.

**An toàn với anti-cheat:** RamGuard **không bao giờ** mở hay chỉnh tiến trình game, launcher (Riot Client, LeagueClient, Garena, FC launcher) hay anti-cheat (Vanguard, XIGNCODE3, Nexon Game Security). Nó chỉ đọc *tên* tiến trình để biết game đang chạy. Các tên này nằm trong danh sách cấm cứng: kể cả khi bạn tự thêm vào `--apps`, RamGuard cũng bỏ qua.

```
.\ramguard.exe --games "league of legends.exe,fczf.exe,valorant-win64-shipping.exe"
.\ramguard.exe --game-apps "steamwebhelper.exe,spotify.exe"
.\ramguard.exe --no-game-mode
```

Mức tăng FPS phụ thuộc máy: rõ nhất trên máy 8 GB RAM hoặc CPU 4 nhân, khi Discord/Zalo/Steam đang chiếm RAM và CPU. Trên máy mạnh, lợi ích chủ yếu là **ít bị khựng** hơn chứ không tăng FPS trung bình nhiều.

Lưu ý: "trim" chỉ làm con số RAM giảm tạm thời. Phần mang lại lợi ích thật là **ưu tiên bộ nhớ thấp**: khi máy thiếu RAM, Windows sẽ lấy lại RAM từ Zalo/Discord trước, không lấy của game hay trình duyệt.

## AI app thu xuống khay (Claude, Gemini, Antigravity)

Các ứng dụng AI trên desktop (`claude.exe`, `gemini.exe`, `antigravity.exe`) thường không thoát hẳn khi bạn bấm nút **X** mà ẩn xuống khay hệ thống và giữ 0,3–2 GB RAM.

- Khi không còn cửa sổ nào của app đang hiện (và không phát âm thanh) trong 3 lượt liên tiếp, RamGuard **chỉ hạ ưu tiên bộ nhớ** và **trim RAM** một lần (bỏ qua ngưỡng `--trim-above`; nếu vẫn phình vượt `--cap-mb` thì trim tiếp theo giới hạn).
- **Không đóng hay tắt (kill) app**, **không bật Efficiency mode** và **không hạ ưu tiên CPU** (kể cả khi đang chơi game), để các phiên agent chạy nền như Claude Code vẫn giữ nguyên tốc độ.
- Khi bạn mở lại cửa sổ app (hoặc khi thoát RamGuard / chạy `--restore`), ưu tiên bộ nhớ được trả về bình thường ngay.
- Tùy chỉnh hoặc tắt tính năng này:

```
.\ramguard.exe --tray-apps "claude.exe,gemini.exe"
.\ramguard.exe --tray-apps ""   # tắt tính năng AI app thu xuống khay
```

## AI tự quản lý (tùy chọn, `--ai`)

Cần Antigravity CLI (`agy`) đã cài và đăng nhập. Chạy:

```
.\ramguard.exe --ai
```

- Lúc mở (sau 20 giây), mỗi 30 phút và mỗi khi vào game, RamGuard hỏi AI một lần. Mỗi lần mất khoảng 15 giây, chạy trên luồng riêng nên **vòng theo dõi 3 giây không bao giờ phải chờ AI**.
- **Dữ liệu gửi đi** (qua máy chủ của Antigravity): tên tối đa 15 app nền nặng nhất kèm số MB RAM, % RAM máy, game đang chạy, cấu hình hiện tại. Không gửi gì khác.
- **AI chỉ được phép:** thêm tối đa 3 app nền mỗi lần (tối đa 5 app cả phiên) vào danh sách siết, đổi ngưỡng trim trong khoảng 60–95%, bật/tắt Efficiency mode. Mọi thay đổi và lý do (tiếng Việt) được in ra màn hình, chỉ có hiệu lực trong phiên đang chạy.
- **Lớp bảo vệ:** AI chỉ được chọn trong danh sách ứng viên RamGuard đã lọc sẵn, không có game, launcher, anti-cheat, app hệ thống, bảo mật hay driver. Kết quả được kiểm tra lại trước khi áp dụng. `agy` chạy ở chế độ chỉ đọc, sandbox, trong thư mục trống, bị tắt sau 150 giây, và bị tắt theo cả cây tiến trình khi RamGuard thoát.
- Khi thoát, app do AI thêm được trả về bình thường hoàn toàn.

```
.\ramguard.exe --ai --ai-every 900                 # hỏi AI mỗi 15 phút
.\ramguard.exe --ai --ai-model gemini-4-neon-low   # đổi model
```

## An toàn khi máy quá tải

RamGuard được làm theo nguyên tắc **có trục trặc thì để app ở trạng thái bình thường**:
- Tắt chế độ QuickEdit của cửa sổ console: lỡ bấm chuột vào cửa sổ không làm RamGuard đứng hình nữa.
- RamGuard tự đặt ưu tiên CPU *Above normal* (nó ngủ gần như suốt, không tốn CPU), để khi máy chạy 100% CPU vẫn kịp trả Discord/Zalo về bình thường lúc bạn mở lên.
- Việc đọc âm thanh chạy trên luồng riêng. Nếu dịch vụ âm thanh Windows bị treo, vòng theo dõi vẫn chạy, và mọi app được coi như **đang gọi** (giữ bình thường) cho tới khi đọc lại được.
- Đọc danh sách tiến trình hay mức RAM bị lỗi (máy cạn bộ nhớ): bỏ qua lượt đó, không trim.
- Không hạ ưu tiên CPU ngoài lúc chơi game, vì đó là thứ dễ làm app giật nhất khi máy 100% CPU.

Nếu RamGuard bị tắt ngang (Task Manager, máy treo), app có thể còn ở Efficiency mode: mở lại RamGuard hoặc chạy `ramguard.exe --restore`.

## Chạy

Nhấp đúp `ramguard.exe`, hoặc chạy trong PowerShell:

```
.\ramguard.exe                 # chạy với mặc định
.\ramguard.exe --an            # chạy ẩn không cửa sổ (tiết kiệm RAM của console)
.\ramguard.exe --cap-mb 400    # giới hạn RAM mỗi app nền 400 MB (mặc định 300; 0 = tắt)
.\ramguard.exe --trim-above 0  # trim theo nhịp như bản cũ, không cần chờ máy thiếu RAM
.\ramguard.exe --no-eco        # không bật Efficiency mode
.\ramguard.exe --help          # xem tất cả tùy chọn
.\ramguard.exe --full-restore  # khi thoát thì trả về bình thường hoàn toàn
.\ramguard.exe --restore       # trả Zalo/Discord về bình thường
```

Chỉ chạy được một bản RamGuard theo dõi tại một thời điểm; mở lại `ramguard.exe` khi đã có bản đang chạy sẽ cho phép nhấn `Y` để tắt bản đó hoặc Enter để giữ nguyên.

Windows SmartScreen có thể cảnh báo vì file chưa được ký số. Bấm **More info → Run anyway**, hoặc tự build từ mã nguồn.

## Chạy ẩn để tiết kiệm RAM

Bản thân cửa sổ console (`conhost.exe` hoặc Windows Terminal) tốn thêm khoảng 16–35 MB RAM. Để chạy theo dõi mà không cần giữ cửa sổ:

- Nhấp đúp **`RamGuard-chay-an.bat`** (tương đương `ramguard.exe --an`). RamGuard sẽ chuyển sang chạy ẩn không cửa sổ rồi tự đóng khung thông báo sau 2 giây.
- **Cách tắt:** mở lại `ramguard.exe`, nhấn **`Y`** rồi **Enter** — bản đang chạy ẩn sẽ khôi phục Zalo/Discord và thoát sạch.
- Trong chế độ theo dõi, RamGuard cũng tự trim bộ nhớ của chính mình sau khi khởi động và mỗi phút một lần.

## Chạy một lần rồi tắt

Bây giờ chỉ cần mở `ramguard.exe` là lượt "chạy 1 lần" đã được thực hiện ngay, không cần chạy file `.bat` riêng nữa.

Nếu chỉ muốn chạy một lần rồi tắt hẳn (không theo dõi), nhấp đúp **`RamGuard-1-lan.bat`** (tương đương `ramguard.exe --once`). Chương trình sẽ:
- hạ ưu tiên bộ nhớ của Zalo/Discord và trim RAM của chúng một lần,
- in kết quả, rồi tự đóng sau 5 giây.

Hiệu lực kéo dài tới khi bạn tắt và mở lại Zalo/Discord. Chế độ này **không** bật Efficiency mode, để app không bị chậm lúc bạn đang dùng. Muốn hủy hiệu lực: chạy `ramguard.exe --restore` hoặc mở lại app.

## Tự build từ mã nguồn (khuyên dùng)

1. Cài Rust: https://rustup.rs (hoặc với MSYS2: `pacman -S mingw-w64-ucrt-x86_64-rust`, rồi thêm `C:\msys64\ucrt64\bin` vào PATH)
2. Trong thư mục này chạy: `cargo build --release`
3. File nằm ở `target\release\ramguard.exe`

## Tự chạy khi mở máy

Nhấn `Win + R`, gõ `shell:startup`, rồi tạo shortcut tới `RamGuard-chay-an.bat` (hoặc tới `ramguard.exe`, trong Properties đặt **Run: Minimized**) trong thư mục vừa mở.
