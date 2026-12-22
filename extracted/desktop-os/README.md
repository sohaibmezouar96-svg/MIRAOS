# MIRAOS 0.4.2 — نظام سطح مكتب Linux بواجهة Mirape

**MIRAOS** صورة Debian Live مخصصة مبنية بـ`live-build` على Debian 13 (trixie)، وليست نظامًا مبنيًا من الصفر. يوفر Debian النواة والتعريفات وsystemd وXorg و`apt/dpkg`؛ ويضيف MIRAOS جلسة Mirape وحزم Rust وأدواته الخاصة، مع بقاء Debian مسؤولًا عن نظام التشغيل الأساسي. لا تستخدم عملية البناء أو الاختبار QEMU؛ طريقة التجربة المقصودة هي الإقلاع من USB على جهاز فعلي.

> **الشفافية التقنية:** Mirape هي واجهة سطح المكتب التي نطوّرها: سطح المكتب، الاختصارات، لوحة النظام، قائمة التطبيقات، البحث، ومركز إعدادات Mirape. يستخدم النظام **Openbox كمدير نوافذ خلفي فقط** لإدارة نوافذ البرامج التقليدية؛ لا نعيد استخدام واجهة XFCE ولا حزمها. ما زال النظام يعتمد Linux kernel وsystemd وudev وXorg من Debian. المتصفح يحمل هوية MIRA ويستخدم Firefox ESR كمحرك ويب؛ كتابة محرك HTML/CSS/JavaScript من الصفر مشروع مستقل ضخم.

## واجهة Mirape

- سطح مكتب مخصص بخلفية هندسية داكنة وبطاقات اختصارات.
- شريط سفلي خاص بالمشروع مع مشغّل Mirape، اختصارات للملفات والمتصفح والمتجر والإعدادات، والوقت وحالة الشبكة.
- قائمة تطبيقات قابلة للبحث، ويمكن فتحها بزر Super + Space أو بالنقر على زر Mirape. تقرأ أيضًا مشغلات `.desktop` المثبّتة، بما فيها مشغلات Flatpak، وتعرضها تلقائيًا.
- نافذة إعدادات Mirape توفر أزرارًا لأدوات إعداد الشاشة والشبكة والصوت مع خيارات ألوان الواجهة، وتحفظ لون التمييز في حساب المستخدم بعد إعادة التشغيل.
- اختصارات لوحة المفاتيح: `Super + Space` لفتح قائمة التطبيقات، `Super + E` للملفات، `Super + Enter` للطرفية، `Alt + Tab` للتبديل بين النوافذ، و`Alt + F4` لإغلاق النافذة.
- الواجهة مكتوبة ببايثون/Tkinter لتكون خفيفة نسبيًا وسهلة التطوير. Openbox مسؤول عن إدارة نوافذ التطبيقات فقط، وليس عن رسم سطح مكتب Mirape.
- تدعم الواجهة الإنجليزية والفرنسية والعربية، مع حفظ اختيار اللغة للمستخدم، اتجاه RTL للعربية، وحقول XDG المحلية في مشغلات التطبيقات. تخطيطات المفاتيح هي الفرنسية والعربية والإنجليزية (US)، والتبديل عبر Alt+Shift.

## مكونات MIRAOS

- **Mirape:** سطح المكتب واللوحة وقائمة التطبيقات والإعدادات الخاصة بنا.
- **MIRA Store (`mira-store`):** برنامج Rust بلا مكتبات خارجية، يجمع التطبيقات الحقيقية من فهرس Flathub وكتالوج apt مصنّف، ويعرض البحث والتفاصيل وحالة التثبيت والتوصية حسب profile. Flatpak يثبت للمستخدم؛ عمليات apt تطلب صلاحية مسؤول عبر PolicyKit.
- **Hardware profiles:** `mira-profile` يقيس RAM والأنوية المتاحة والمساحة والمعمارية ودعم i386. يختار Lite (<4 GiB)، Balanced (4–8 GiB)، أو Full (>8 GiB). يمكن حفظ override من المتجر؛ التوصيات تتغير فورًا.
- **عزل التطبيقات:** Flatpak هو المسار الافتراضي؛ يمنح التطبيقات صلاحيات sandbox وبيانات تطبيق مستقلة. لا يعني ذلك أن لكل تطبيق خادم مستودع منفصلًا: التطبيقات تأتي من مستودع موثوق مشترك مع هوية App ID مستقلة.
- **MIRA Compatibility (`mira-compat`):** ينشئ حاوية Distrobox منفصلة لكل تطبيق/معرّف مع HOME منفصل ومجلد حزم مركّب للقراءة فقط، ويدعم قواعد Debian أو Fedora أو Arch. Distrobox أداة توافق متكاملة مع سطح المكتب وليست حدًا أمنيًا مماثلًا لـFlatpak؛ استخدم Flatpak للتطبيقات التي تحتاج عزلًا أقوى. لا يمكن ضمان تشغيل كل برنامج؛ بعض البرامج تتطلب تعريفات أو مكتبات أو معمارية غير متوفرة.
- **MIRA Browser (`mira-browser`):** مشغل Rust بملف تعريف مستقل وصفحة بداية MIRA، ويستخدم Firefox ESR كمحرك ويب.
- **MIRA AI (`mira-ai`):** مساعد محلي اختياري يعتمد Ollama. النموذج الافتراضي المقترح `qwen2.5:0.5b`. لا يتم تثبيت المحرك أو تنزيل النموذج دون موافقة المستخدم. التشغيل المحلي مجاني بعد تنزيل النموذج، لكنه يستهلك RAM ومساحة وCPU.
- **`core-os`, `pkg-manager`, `ui-compositor`:** أدوات Rust تجريبية/إدارية محفوظة داخل المشروع؛ `ui-compositor` القديم ليس واجهة Mirape الافتراضية. systemd هو PID 1، وdpkg/apt يظلان مسؤولي حزم النظام، وFlatpak مسؤول تطبيقات المتجر.

## بناء ISO على جهاز البناء

المتطلبات: Debian 13 (trixie) x86_64، اتصال إنترنت، مساحة فارغة 25–35 GB، ويفضل 8 GB RAM أثناء بناء ISO. يحتاج Rust/Cargo 1.85+.

```bash
sudo apt update
sudo apt install build-essential rustc cargo live-build=1:20250814 debootstrap xorriso \
  grub-pc-bin grub-efi-amd64-bin syslinux-common syslinux-utils isolinux \
  mtools squashfs-tools cpio rsync dosfstools

chmod +x scripts/*.sh
./scripts/build-all.sh
./scripts/build-iso.sh --profile balanced
scripts/verify-iso.sh
```

ملفات `config/package-lists/miraos.list.chroot` أساسية دائمًا، و`config/package-profiles/{lite,balanced,full}.packages` تحدد الإضافات الاختيارية للصورة. اختر profile البناء وفق الجهاز المستهدف؛ لا يستنتج builder عتاد الهدف من حاسوب البناء. profile التشغيل يكتشف العتاد الفعلي ويضبط توصيات المتجر فقط، ولا يثبت أو يحذف البرامج تلقائيًا.

يستخدم البناء لقطة Debian snapshot ثابتة ومرايا الأمان المحددة في `config/live-build.conf`. غيّر تاريخ اللقطة عمدًا عند تحديث قاعدة الحزم. يلزم live-build من Debian 13 الذي يدعم إعداد BIOS/UEFI في المشروع؛ يفحص `scripts/check-live-build.sh` التوافق ويرفض الإصدارات الأقدم قبل بدء البناء.

الناتج المتوقع بعد نجاح البناء:

```text
dist/MIRAOS-0.4.2-amd64.iso
dist/MIRAOS-0.4.2-amd64.iso.sha256
```

هذا الأمر لا يشغّل QEMU. بناء ISO ينزّل حزم Debian ويحتاج صلاحيات root في مرحلة live-build. يجب بناء الصورة على جهازك؛ لا ندّعي وجود ISO جاهز أو اختبار إقلاع لم يحدث بعد.

## مسار الإقلاع وتشخيصه

تستخدم الصورة الهجينة مدخل BIOS عبر Syslinux ومدخل UEFI عبر GRUB EFI. يحمّل `live-boot` نظام Debian الحي، ثم يشغّل `live-config` لإنشاء المستخدم `mira` وقت الإقلاع بالمجموعات المحددة في `etc/live/config.conf.d`. تخطيطات لوحة المفاتيح الفرنسية والعربية والإنجليزية (US)، ويمكن التبديل بينها بـ Alt+Shift. أُضيف `console-setup` لضمان توفر إعدادات التخطيط، و`pipewire-pulse` لتوافق الصوت مع التطبيقات التقليدية. تضمن قاعدة systemd الإضافية أن تنتهي `live-config.service` قبل بدء LightDM، حتى يكون المستخدم `mira` قد أُنشئ قبل الدخول التلقائي. بعد ذلك يبدأ systemd خدمة LightDM، ويختار LightDM جلسة `mirape` من `usr/share/xsessions/mirape.desktop`. تشغّل الجلسة D-Bus وOpenbox كمدير نوافذ، ثم سطح مكتب Mirape.

للتشخيص، راجع `~/.cache/miraos/logs/mirape-session.log`. ويمكن فحص إعدادات الإقلاع المصدرية بواسطة `scripts/check-boot.sh`. نجاح هذا الفحص لا يعني أن Firmware كل جهاز سيدعم الصورة؛ يجب اختبار USB فعليًا.

## البناء السحابي من المتصفح (GitHub Codespaces)

أُضيف إعداد `.devcontainer` خاص بـDebian 13 وسكربتات `cloud-setup-codespaces.sh` و`cloud-preflight.sh` و`cloud-build.sh`. يطلب إعداد Codespaces آلة 4 CPU و16 GB RAM و64 GB storage، ويثبت Rust 1.85+ وlive-build وأدوات فحص Mirape. راجع `docs/CLOUD_CODESPACES_AR.md` للخطوات وحدود الحصة المجانية.

شغّل `sudo scripts/cloud-preflight.sh` أولًا؛ فهو يتأكد من المساحة ومن قدرة mount المطلوبة لـlive-build قبل أي بناء كبير. بعد نجاحه فقط شغّل `sudo scripts/cloud-build.sh`. لا تضمن Codespaces سماح mount في كل إعداد؛ إن رفضته البيئة فتوقف ولا تحاول تجاوز قيود الحاوية، واستخدم خادم Linux كاملًا بموافقة ولي أمرك إذا كان مدفوعًا. Codespaces يبني ISO ولا يشغّل جلسة MIRAOS الافتراضية ولا يستخدم QEMU.

## التجربة من USB حقيقي

1. انسخ ملفات USB المهمة احتياطيًا؛ كتابة ISO تمسح USB المختار.
2. اكتب ISO على USB باستخدام Balena Etcher أو أداة موثوقة.
3. أقلع جهازك من USB واختر Live Session.
4. لا تثبّت على القرص الداخلي في أول تجربة. اختبر Wi-Fi والصوت والشاشة والنوم أولًا.
5. سيبدأ معالج أول تشغيل ويسألك عن تفعيل MIRA AI الاختياري ومصدر Flathub.

## استخدام المتجر والبرامج

```bash
mira-store sync
mira-profile detect --json
mira-store profile
mira-store catalog --source all --recommended-only
mira-store catalog --source all --category Media
mira-store info --source apt vlc
mira-store install --source flatpak org.mozilla.firefox
mira-store install --source apt vlc
mira-store update --source apt vlc
mira-store remove --source apt vlc
```

`mira-store profile set auto|lite|balanced|full` يحفظ اختيارًا يدويًا للمستخدم. تحديث apt وإزالته يتطلبان مسؤولًا مخوّلًا؛ حساب الجلسة الحية `mira` غير إداري عمدًا. لا تثبّت ملفات عشوائية من الإنترنت.

## تشغيل برامج Windows

تتضمن صور Balanced وFull Wine 64-bit و32-bit وWinetricks وخطوط Wine الأساسية. ينشئ `mira-wine --setup` prefix افتراضيًا لكل مستخدم، كما يرتبط نوع `.exe` بمشغل يطلب تأكيدًا قبل التنفيذ:

```bash
mira-wine --setup
mira-wine ~/Downloads/installer.exe
WINEPREFIX="$HOME/.local/share/miraos/wine/test" winetricks corefonts
```

يمكن تشغيل كثير من برامج Win32/Win64 المكتبية بعد التثبيت، لكن Wine ليس Windows ولا sandbox؛ التطبيقات تعمل بصلاحيات المستخدم. بعض البرامج تحتاج runtimes أو مكتبات عبر Winetricks، وقد تفشل البرامج المعتمدة على تعريفات kernel أو DRM أو anti-cheat أو DirectX غير المدعوم. لا تُنزّل مكونات winetricks إلا من مصادر موثوقة. Lite لا يضم Wine لتقليل الحجم والذاكرة.

## برامج من توزيعات أخرى

```bash
mira-compat create debian my-deb-app
mira-compat enter my-deb-app
mira-compat create fedora my-rpm-app
mira-compat enter my-rpm-app
mira-compat create arch my-arch-app
mira-compat enter my-arch-app
```

هذه أوامر لإنشاء بيئة توافق منفصلة لكل اسم. تثبيت الحزمة داخل البيئة يتم وفق مدير الحزم الخاص بالتوزيعة. لا تخلط حزم `.deb` و`.rpm` مع ملفات نظام MIRAOS الأساسية.

## MIRA Browser وMIRA AI

```bash
mira-browser
mira-browser https://www.mozilla.org
mira-ai setup qwen2.5:0.5b
mira-ai chat
```

Firefox ESR هو محرك العرض والتنفيذ. يتطلب MIRA AI تثبيت Ollama أولًا من https://ollama.com/download، وسيطلب البرنامج الموافقة قبل تنزيل النموذج.

## حدود الإصدار

- لا يوجد محرك نواة مستقل ولا تعريفات أجهزة مكتوبة من الصفر.
- Mirape واجهة مخصصة، لكنها لا تستبدل Xorg أو Linux kernel. Openbox مدير نوافذ خلفي فقط.
- لا يمكن ضمان تشغيل أي برنامج من أي توزيعة؛ Flatpak وDistrobox يحسّنان التوافق مع بقاء قيود المعمارية والتعريفات والاعتماديات.
- عدد التطبيقات ديناميكي من فهرس Flathub، وليس ضمانًا بأن كل تطبيق يعمل على كل جهاز.
- لا يوجد محرك متصفح جديد؛ Firefox ESR هو المحرك.
- MIRA AI اختياري، وقد يكون بطيئًا على أجهزة CPU قديمة حتى مع نموذج صغير.
- يجب اختبار ISO على USB فعلي قبل استخدامه يوميًا. لا توجد نتيجة اختبار عتاد حقيقي مرفقة بهذا الإصدار.
