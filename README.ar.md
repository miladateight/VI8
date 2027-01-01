<p align="center"><img src="art/iran.svg" alt="Iran" width="92"></p>

<p align="center"><a href="README.md">English</a> &nbsp;·&nbsp; <a href="README.fa.md">فارسی</a> &nbsp;·&nbsp; <a href="README.de.md">Deutsch</a> &nbsp;·&nbsp; <b>العربية</b></p>

<p align="center"><img src="art/banner.svg" alt="VI8" width="100%"></p>

<p align="center">
  <a href="https://github.com/miladateight/VI8/releases/latest"><img src="https://img.shields.io/github/v/release/miladateight/VI8?label=download&style=for-the-badge&labelColor=170d26&color=ff5f86" alt="Download"></a>
  <a href="https://github.com/miladateight/VI8/releases"><img src="https://img.shields.io/github/downloads/miladateight/VI8/total?label=downloads&style=for-the-badge&labelColor=170d26&color=ff7a6a" alt="Downloads"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-ff8a4c?style=for-the-badge&labelColor=170d26&color=ff8a4c" alt="Windows 10, 11 x64">
  <img src="https://img.shields.io/badge/Rust-core-ffa24d?style=for-the-badge&labelColor=170d26&color=ffa24d" alt="Rust">
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-GPL--3.0-ffc15e?style=for-the-badge&labelColor=170d26&color=ffc15e" alt="GPL-3.0"></a>
</p>

<p align="center"><b><a href="#what">ماذا يفعل</a> &nbsp;·&nbsp; <a href="#speed">ما مدى سرعته</a> &nbsp;·&nbsp; <a href="#download">التنزيل</a> &nbsp;·&nbsp; <a href="#start">التشغيل الأول</a> &nbsp;·&nbsp; <a href="#pc">هل يعمل على حاسوبي؟</a> &nbsp;·&nbsp; <a href="#how">كيف يعمل</a></b></p>

<div dir="rtl">

**يشغّل <span dir="ltr">VI8</span> لعبة Xbox Series التي تملكها على حاسوب Windows.** ليس محاكيًا: كود اللعبة نفسه يعمل مباشرة على معالجك، ويجيب <span dir="ltr">VI8</span> بدلًا من جهاز الألعاب، من الرسوميات إلى الصوت والتخزين وأذرع التحكم. كُتب بلغة Rust وله هدف قبل كل شيء: **صور تأتي بانتظام**.

> ⚠️ **مهم:** لا توجد هنا ملفات اللعبة ولا كودها ولا محتواها ولا ملفات الحفظ. تحتاج إلى نسختك الخاصة من اللعبة. <span dir="ltr">VI8</span> مستقل عن مطوّر اللعبة وناشرها.

<p align="center"><img src="art/launcher.jpg" alt="VI8" width="92%"></p>

<p align="center"><img src="art/keyboard.jpg" alt="" width="46%"> &nbsp; <img src="art/mods.jpg" alt="" width="46%"></p>

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="what"></a>

## ✨ ماذا يفعل من أجلك

| | |
|---|---|
| 🎯 **يلائم نفسه مع حاسوبك** | يحلّق ثلاث جولات فوق المدينة ويقيس، ثم يكتب ملف إعدادات لمعالجك وبطاقتك وذاكرتك |
| 🌊 **يحافظ على انتظام الصور** | تأتي كل صورة بإيقاع ثابت، حتى تحت حد الإطارات |
| ⚡ **يستفيد من كل الأنوية** | عدة خيوط تترجم أوامر الرسم معًا، بقدر ما يحتمل معالجك |
| 🧊 **يتجنب التوقفات** | خطوط الرسم جاهزة في الذاكرة قبل الحاجة إليها |
| 🧠 **يستعمل الذاكرة الفائضة** | مع 32 غيغابايت يوضع كود اللعبة وذاكرتها في صفحات كبيرة، فيخفّ العمل عن المعالج |
| 🛟 **ينجو من انهيار معروف** | يُلتقط انهيار اللعبة عند القفز إلى منطقة أخرى وتستمر اللعبة |
| 🖼️ **ترقية صورة حديثة** | DLSS وFSR وXeSS، وبالدقة الأصلية حين تتسع البطاقة |
| ⌨️ **مفاتيح كما على الحاسوب** | لكل إجراء مفتاحه الخاص، يظهر على صورة لوحة المفاتيح ويتغيّر بنقرة واحدة |
| 🧩 **تعديلات مرتّبة** | مفتاح تشغيل واحد لكل تعديل، وتحديثات من صفحة صاحبه، وطريق للرجوع |
| 🔄 **يحدّث نفسه** | يجد الإصدارات الجديدة ويتحقق من سلامتها ويثبتها بنقرة واحدة ثم يفتح من جديد |
| 🎛️ **مشغّل ستحبه** | شرح لكل إعداد، وملفات إعدادات، وتعديلات، وملفات حفظ، وفحص للنظام، بـ 15 لغة |

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="speed"></a>

## 🌆 ما مدى سرعته

الإطارات في الثانية، مكانًا بعد مكان. الرقم المضيء هو المتوسط، والرقم داخل الشريط هو أبطأ واحد بالمئة من الصور. دون إطارات مولّدة.

<p align="center"><img src="art/speed.svg" alt="FPS" width="100%"></p>

<sub>المعالج Core i5-9500 والبطاقة RTX 3070 بدقة 1080p، وDLSS بالدقة الأصلية، وحد 40 إطارًا، مع كثافة كاملة للمارة والمرور. متوسط ثماني جولات في المدينة وخمس في كل مكان آخر، ديسمبر 2026: أكثر من الأصل بنسبة 8 إلى 18 %، بالتناوب وبالإعدادات نفسها. [كل الأرقام](VERSIONS.md).</sub>

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="download"></a>

## 🌴 التنزيل

| | في [صفحة الإصدارات](https://github.com/miladateight/VI8/releases/latest) | |
|---|---|---|
| **المثبّت** | <span dir="ltr">`VI8-…-Setup.exe`</span> | يثبَّت لك وحدك، دون صلاحيات المسؤول |
| **المحمول** | <span dir="ltr">`VI8-…-portable.zip`</span> | فك ضغطه في أي مكان وشغّل `VI8.exe` |
| **Full Mod** | <span dir="ltr">`VI8-Full-Mod-…`</span> | VI8 مع مجموعة تعديلات جيدة تُثبَّت من تلقاء نفسها: [ما هي ولمن هي](mods/FULL-MOD.md). عند التشغيل الأول يُنزَّل نحو 1.7 غيغابايت من صفحات صانعيها |

البرامج غير موقّعة رقميًا، لذلك قد يسألك Windows قبل التشغيل الأول. يبيّن ملف `SHA256SUMS.txt` في الصفحة نفسها إن كان التنزيل سليمًا. ابتداءً من الإصدار 0.0.22 يحدّث <span dir="ltr">VI8</span> نفسه.

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="start"></a>

## 🌅 التشغيل الأول

1. **اختر مجلد اللعبة.** كل ما عدا ذلك في مكانه.
2. **أحضر ملفات الحفظ** أو تخطَّ ذلك.
3. **اضغط PLAY.** التشغيل الأول يُنشئ برنامج اللعبة ومظلّلاتها على جهازك ويستغرق عدة دقائق، مرة واحدة فقط.
4. **استرخِ.** يحلّق <span dir="ltr">VI8</span> ثلاث جولات، نحو عشر دقائق، ثم يختار الترقية والحدّة والخامات ومسافة الرسم وحد الإطارات وفق ما قاسه. لا تستخدم الحاسوب أثناء ذلك.

يمكنك إعادة الخطوة 4 في أي وقت: <span dir="ltr">**System → Benchmark → Fit to this PC**</span>. تُحفظ النتيجة في ملف إعدادات خاص، ويعيد زر *Undo* إعداداتك.

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="pc"></a>

## 🛣️ هل يعمل على حاسوبي؟

| | المطلوب | الجيد |
|---|---|---|
| **البطاقة** | NVIDIA RTX أو AMD RX 6000 أو أحدث | ذاكرة 8 غيغابايت أو أكثر |
| **المعالج** | 64 بت مع AVX2 | 6 أنوية أو أكثر: في المدينة المعالج هو الأهم |
| **الذاكرة** | 16 غيغابايت | 32 غيغابايت |
| **القرص** | SSD | NVMe |
| **النظام** | Windows 10 أو 11، 64 بت | تعريف رسوميات حديث |

- البطاقات ذات 6 غيغابايت مثل RTX 4050 تحصل على خامات أصغر.
- تستعمل بطاقات AMD تقنية FSR بدلًا من DLSS، ودعمها تجريبي.
- بطاقات Radeon الأقدم من RX 6000، مثل RX 580، لها نواة خاصة بها. **لم تُجرَّب بعد على بطاقة حقيقية**؛ يذكر آخرون من 8 إلى 18 إطارًا في الثانية.

**اختُبر على** معالج Core i5-9500 مع بطاقة RTX 3070 (8 غيغابايت) وذاكرة 32 غيغابايت وWindows 11. ينبغي أن يعمل على حواسيب أخرى، لكن ذلك لم يثبت بعد: أخبرنا بالنتيجة في [Issues](https://github.com/miladateight/VI8/issues).

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="how"></a>

## 🔬 كيف يعمل

```mermaid
flowchart LR
  T["كود اللعبة<br/>على معالجك"] --> C["طلبات من جهاز الألعاب"]
  C --> G["الرسوميات: تُدوَّن<br/>وتترجمها عدة خيوط"]
  C --> S["الصوت والتخزين والإدخال والحفظ"]
  G --> D["Direct3D 12"] --> U["DLSS · FSR · XeSS"] --> P["إيقاع منتظم"] --> M["شاشتك"]
  classDef a fill:#221436,stroke:#ff5f86,color:#fff5f8
  class T,C,G,S,D,U,P,M a
```

- **اللعبة لا تُحاكى.** لجهاز الألعاب والحاسوب النوع نفسه من المعالجات، فيعمل كودها كما هو.
- **أمر الرسم يُدوَّن فقط** حين تصدره اللعبة، وتترجمه خيوط <span dir="ltr">VI8</span> إلى جانبها كي لا تتوقف خيوط اللعبة.
- **تُترجم المظلّلات مرة واحدة**، وتبقى على القرص وتُجهَّز قبل اللعب.
- **تُبنى النواة وفق ما تفعله حقًا أثناء اللعب**، بملف قياس أُخذ داخل اللعبة.
- **لا يبقى شيء بالظن.** يبقى التغيير فقط إن أظهرت جولات متناوبة أنه مفيد. وما *لم* ينجح مكتوب أيضًا في [LAB.md](LAB.md).

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="build"></a>

## 🛠️ ابنِه بنفسك

تحتاج إلى Rust (الإصدار المستقر مع MSVC) وWindows SDK وNode.js، انظر [CONTRIBUTING.md](VI8-next/CONTRIBUTING.md). المصدر في `VI8-next/` وأدوات القياس في `tools/` والأفكار التي لم تنجح في `rejected/`. النواة:

```powershell
cargo build --release --locked -p vi8-runtime --bin vi8-runtime --target x86_64-pc-windows-msvc
```

<p align="center"><img src="art/line.svg" alt="" width="100%"></p>

<a id="thanks"></a>

## 🌙 الرخصة والشكر

رخصة GNU GPL الإصدار 3، انظر [LICENSE](LICENSE). <span dir="ltr">VI8</span> تفرّع (fork) من [VODKA](https://vodka.build/) 0.9.2 لصاحبه **skuza** والمساهمين فيه، وقد غُيّر منذ ديسمبر 2026، وكل تغيير موجود في سجل هذا المستودع. وأسماء كل من أسهم عمله فيه في [CREDITS.md](CREDITS.md). شكرًا لهم، ولكل من عمل على `larp` من قبل، ولفريق VIrage على أداة القياس.

</div>
