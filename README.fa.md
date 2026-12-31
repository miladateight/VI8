<p align="center"><img src="art/iran.svg" alt="Iran" width="92"></p>

<p align="center"><a href="README.md">English</a> &nbsp;·&nbsp; <b>فارسی</b> &nbsp;·&nbsp; <a href="README.de.md">Deutsch</a> &nbsp;·&nbsp; <a href="README.ar.md">العربية</a></p>

<p align="center"><img src="art/banner.svg" alt="VI8" width="100%"></p>

<p align="center">
  <a href="https://github.com/miladateight/VI8/releases/latest"><img src="https://img.shields.io/github/v/release/miladateight/VI8?label=download&style=for-the-badge&labelColor=170d26&color=ff5f86" alt="Download"></a>
  <a href="https://github.com/miladateight/VI8/releases"><img src="https://img.shields.io/github/downloads/miladateight/VI8/total?label=downloads&style=for-the-badge&labelColor=170d26&color=ff7a6a" alt="Downloads"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-ff8a4c?style=for-the-badge&labelColor=170d26&color=ff8a4c" alt="Windows 10, 11 x64">
  <img src="https://img.shields.io/badge/Rust-core-ffa24d?style=for-the-badge&labelColor=170d26&color=ffa24d" alt="Rust">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0-ffc15e?style=for-the-badge&labelColor=170d26&color=ffc15e" alt="GPL-3.0"></a>
</p>

<p align="center"><b><a href="#what">چه می‌کند</a> &nbsp;·&nbsp; <a href="#speed">چقدر سریع است</a> &nbsp;·&nbsp; <a href="#download">دانلود</a> &nbsp;·&nbsp; <a href="#start">اولین اجرا</a> &nbsp;·&nbsp; <a href="#pc">روی سیستم من اجرا می‌شود؟</a> &nbsp;·&nbsp; <a href="#how">چطور کار می‌کند</a></b></p>

<div dir="rtl">

**<span dir="ltr">VI8</span> بازی اکس‌باکس سری که خودت داری را روی ویندوز اجرا می‌کند.** شبیه‌ساز نیست: کد خود بازی مستقیم روی پردازنده‌ی تو اجرا می‌شود و <span dir="ltr">VI8</span> به جای کنسول به آن جواب می‌دهد؛ از گرافیک تا صدا، حافظه و دسته. با Rust نوشته شده و بیشتر از هر چیز برای یک هدف ساخته شده: **تصویر روان و یکنواخت**.

> ⚠️ **مهم:** هیچ فایل، کد یا سیوی از بازی اینجا نیست. باید نسخه‌ی خودت از بازی را داشته باشی. <span dir="ltr">VI8</span> هیچ وابستگی‌ای به سازنده و ناشر بازی ندارد.

<p align="center"><img src="art/launcher.jpg" alt="VI8" width="92%"></p>

<p align="center"><img src="art/keyboard.jpg" alt="" width="46%"> &nbsp; <img src="art/mods.jpg" alt="" width="46%"></p>

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="what"></a>

## ✨ چه کاری برایت می‌کند

| | |
|---|---|
| 🎯 **خودش را با سیستم تو هماهنگ می‌کند** | سه دور روی شهر پرواز می‌کند، اندازه می‌گیرد و برای پردازنده، کارت و رم تو یک پروفایل می‌سازد |
| 🌊 **تصویر را یکنواخت نگه می‌دارد** | فریم‌ها با ضرب ثابت می‌آیند، حتی زیر سقف فریم |
| ⚡ **از همه‌ی هسته‌ها کار می‌کشد** | چند رشته هم‌زمان دستورهای رسم بازی را ترجمه می‌کنند، به اندازه‌ای که پردازنده‌ات می‌کشد |
| 🧊 **گیر نمی‌کند** | پایپ‌لاین‌ها پیش از نیاز در حافظه آماده‌اند |
| 🧠 **رم اضافه را به کار می‌گیرد** | با ۳۲ گیگ رم، کد و حافظه‌ی بازی در صفحه‌های بزرگ می‌نشیند و کار پردازنده سبک‌تر می‌شود |
| 🛟 **جلوی یک کرش شناخته‌شده را می‌گیرد** | کرش بازی هنگام پرش به منطقه‌ی دیگر گرفته می‌شود و بازی ادامه پیدا می‌کند |
| 🖼️ **آپ‌اسکیل مدرن** | DLSS و FSR و XeSS، و اگر کارت جا داشته باشد با وضوح کامل |
| ⌨️ **کلیدها مثل پی‌سی** | هر کار کلید خودش را دارد، روی تصویر کیبورد دیده می‌شود و با یک کلیک عوض می‌شود |
| 🧩 **مادهای مرتب** | برای هر ماد یک کلید روشن و خاموش، به‌روزرسانی از صفحه‌ی سازنده‌اش و راه برگشت به نسخه‌ی قبل |
| 🔄 **خودش به‌روز می‌شود** | نسخه‌ی تازه را پیدا می‌کند، سالم بودنش را می‌سنجد، با یک کلیک نصب می‌کند و دوباره باز می‌شود |
| 🎛️ **لانچری که دوستش خواهی داشت** | توضیح برای هر تنظیم، پروفایل، ماد، سیو و بررسی سلامت سیستم، به ۱۵ زبان |

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="speed"></a>

## 🌆 چقدر سریع است

فریم بر ثانیه، جا به جا. عدد روشن میانگین است و عدد داخل نوار، کندترین یک درصد فریم‌ها. بدون فریم ساختگی.

<p align="center"><img src="art/speed.svg" alt="FPS" width="100%"></p>

<sub>پردازنده‌ی Core i5-9500، کارت RTX 3070، وضوح ۱۰۸۰، DLSS با وضوح کامل، سقف ۴۰ فریم، جمعیت و ترافیک کامل. میانگین هشت پرواز در شهر و پنج پرواز در هر جای دیگر، دسامبر ۲۰۲۶: ۸ تا ۱۸ درصد بیشتر از نسخه‌ی اصلی، نوبتی و با همان تنظیمات. [همه‌ی عددها](VERSIONS.md).</sub>

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="download"></a>

## 🌴 دانلود

| | در [صفحه‌ی ریلیزها](https://github.com/miladateight/VI8/releases/latest) | |
|---|---|---|
| **نصبی** | <span dir="ltr">`VI8-…-Setup.exe`</span> | فقط برای کاربر خودت نصب می‌شود و دسترسی ادمین نمی‌خواهد |
| **پرتابل** | <span dir="ltr">`VI8-…-portable.zip`</span> | هرجا خواستی باز کن و `VI8.exe` را اجرا کن |
| **فول ماد** | <span dir="ltr">`VI8-Full-Mod-…`</span> | خود VI8 همراه با چند ماد خوب که خودشان نصب می‌شوند: [کدام‌ها، و کار چه کسانی](mods/FULL-MOD.md). بار اول حدود ۱٫۷ گیگابایت دیگر از صفحه‌ی سازنده‌ها دانلود می‌شود |

برنامه‌ها امضای دیجیتال ندارند، پس ممکن است ویندوز بار اول سؤال کند. با `SHA256SUMS.txt` در همان صفحه می‌توانی سالم بودن دانلود را بسنجی. از نسخه‌ی 0.0.22 به بعد خود برنامه به‌روز می‌شود.

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="start"></a>

## 🌅 اولین اجرا

1. **پوشه‌ی بازی را انتخاب کن.** بقیه‌ی چیزها سر جایشان هستند.
2. **سیوهایت را بیاور**، یا ردش کن.
3. **شیدرها را آماده کن.** کمی طول می‌کشد، ولی فقط یک بار.
4. **تکیه بده.** <span dir="ltr">VI8</span> سه دور پرواز می‌کند (حدود ده دقیقه) و از روی نتیجه، آپ‌اسکیلر، وضوح، تکسچر، فاصله‌ی دید و سقف فریم را انتخاب می‌کند. در این مدت با سیستم کاری نداشته باش.

مرحله‌ی ۴ را هر وقت خواستی می‌توانی تکرار کنی: <span dir="ltr">**System → Benchmark → Fit to this PC**</span>. نتیجه در یک پروفایل جدا می‌نشیند و با *Undo* تنظیمات خودت برمی‌گردد.

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="pc"></a>

## 🛣️ روی سیستم من اجرا می‌شود؟

| | لازم | خوب |
|---|---|---|
| **کارت گرافیک** | NVIDIA RTX یا AMD RX 6000 به بالا | ۸ گیگ حافظه یا بیشتر |
| **پردازنده** | ۶۴ بیتی با AVX2 | ۶ هسته یا بیشتر؛ در شهر همه‌چیز به پردازنده بستگی دارد |
| **رم** | ۱۶ گیگ | ۳۲ گیگ |
| **دیسک** | SSD | NVMe |
| **سیستم‌عامل** | ویندوز ۱۰ یا ۱۱، ۶۴ بیتی | درایور گرافیک تازه |

- کارت‌های ۶ گیگ مثل RTX 4050 تکسچر کوچک‌تری می‌گیرند.
- کارت‌های AMD به جای DLSS از FSR استفاده می‌کنند. پشتیبانی از آن‌ها هنوز آزمایشی است.
- کارت‌های قدیمی‌تر مثل RX 580 **نمی‌توانند بازی را اجرا کنند**، چون چیزهایی را که شیدرهای بازی لازم دارند ندارند. <span dir="ltr">VI8</span> از خود کارت می‌پرسد و می‌گوید چه چیزی کم است.

**تست‌شده روی** Core i5-9500 با RTX 3070 (۸ گیگ)، ۳۲ گیگ رم و ویندوز ۱۱. سیستم‌های دیگر هم باید کار کنند ولی هنوز ثابت نشده؛ نتیجه را در [Issues](https://github.com/miladateight/VI8/issues) بنویس.

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="how"></a>

## 🔬 چطور کار می‌کند

```mermaid
flowchart LR
  T["کد بازی<br/>روی پردازنده‌ی تو"] --> C["درخواست از کنسول"]
  C --> G["گرافیک: نوشته می‌شود و<br/>چند رشته ترجمه‌اش می‌کنند"]
  C --> S["صدا، حافظه، ورودی، سیو"]
  G --> D["Direct3D 12"] --> U["DLSS · FSR · XeSS"] --> P["زمان‌بندی یکنواخت"] --> M["نمایشگر تو"]
  classDef a fill:#221436,stroke:#ff5f86,color:#fff5f8
  class T,C,G,S,D,U,P,M a
```

- **بازی شبیه‌سازی نمی‌شود.** پردازنده‌ی کنسول و PC از یک خانواده‌اند، پس کد بازی همان‌طور که هست اجرا می‌شود.
- **دستور رسم فقط نوشته می‌شود** و رشته‌های <span dir="ltr">VI8</span> کنار بازی ترجمه‌اش می‌کنند تا کار خود بازی نایستد.
- **شیدرها یک بار ترجمه می‌شوند**، روی دیسک می‌مانند و پیش از بازی آماده‌اند.
- **هسته از روی کار واقعی‌اش در بازی کامپایل می‌شود**، با پروفایلی که داخل خود بازی گرفته شده.
- **هیچ چیز روی حدس نمی‌ماند.** تغییری می‌ماند که پروازهای یکی‌درمیان سودش را نشان بدهند. چیزهایی که جواب ندادند هم در [LAB.md](LAB.md) نوشته شده‌اند.

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="build"></a>

## 🛠️ خودت بسازش

به Rust (نسخه‌ی stable با MSVC)، Windows SDK و Node.js نیاز داری؛ راهنما در [CONTRIBUTING.md](VI8-next/CONTRIBUTING.md) است. سورس در `VI8-next/`، ابزارهای اندازه‌گیری در `tools/` و ایده‌هایی که جواب ندادند در `rejected/` هستند. ساخت هسته:

```powershell
cargo build --release --locked -p vi8-runtime --bin vi8-runtime --target x86_64-pc-windows-msvc
```

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="thanks"></a>

## 🌙 مجوز و تشکر

مجوز GNU GPL نسخه‌ی ۳، در [LICENSE](LICENSE). <span dir="ltr">VI8</span> فورکی از [VODKA](https://vodka.build/) نسخه‌ی 0.9.2 ساخته‌ی **skuza** و همکارانش است که از دسامبر ۲۰۲۶ تغییر کرده و همه‌ی تغییرها در تاریخچه‌ی همین ریپو هست. نام همه‌ی کسانی که کارشان در آن است در [CREDITS.md](CREDITS.md) آمده. ممنون از آن‌ها، از همه‌ی کسانی که پیش‌تر روی `larp` کار کردند و از تیم VIrage برای بنچمارک.

</div>
