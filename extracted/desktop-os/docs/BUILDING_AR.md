# دليل بناء MIRAOS 0.4.2 بواجهة Mirape

## المتطلبات
- Debian 13 (trixie) x86_64 لصورة بناء متوافقة؛ مضيف Ubuntu 24.04 مع `live-build 3.0` غير مدعوم لمسار BIOS/UEFI هذا.
- Rust/Cargo 1.85 أو أحدث.
- اتصال إنترنت ومساحة 25–35 GB.
- يفضّل 8 GB RAM لبناء الصورة.

```bash
sudo apt update
sudo apt install build-essential rustc cargo live-build=1:20250814 debootstrap xorriso \
  grub-pc-bin grub-efi-amd64-bin syslinux-common syslinux-utils isolinux \
  mtools squashfs-tools cpio rsync dosfstools
```

## بناء وفحص المكونات

```bash
./scripts/build-all.sh
```

يشغّل فحوصات مشروع Rust وملفات Mirape Python وXML والسكربتات، واختبارات profile بقيم mock، بالإضافة إلى `scripts/check-boot.sh` الذي يفحص خيارات live-build، وإنشاء المستخدم وقت الإقلاع، وربط LightDM بجلسة Mirape. ويمكن تشغيل `scripts/check-mirape.sh` و`python3 scripts/test-mira-profile.py` و`bash scripts/check-boot.sh` منفصلة. لا يشغّل محاكيًا.

## بناء ISO

```bash
./scripts/build-iso.sh
scripts/verify-iso.sh
```

اختر حزمة الصورة الموجهة للجهاز صراحةً باستخدام `--profile lite|balanced|full`؛ الافتراضي `balanced`. الملفات الأساسية في `config/package-lists/miraos.list.chroot`، أما `config/package-profiles/*.packages` فتضيف برمجيات أخف في Lite، وWine القياسي في Balanced، ومجموعة التطبيقات الكاملة وWine في Full. لا يستنتج البناء عتاد الهدف من مواصفات جهاز البناء.

يمكن اختيار حزم الصورة المستهدفة عبر `./scripts/build-iso.sh --profile lite|balanced|full`. لا تستخدم مواصفات جهاز البناء لاختيار حزم ISO موجهة إلى جهاز آخر. يفصل البناء القاعدة الأساسية دائمًا عن ملفات الإضافات في `config/package-profiles/`.

الناتج `dist/MIRAOS-0.4.2-amd64.iso`. يحتاج `live-build` إلى تنزيل حزم Debian 13 وإلى صلاحيات root في مرحلة chroot. يقرأ البناء مرايا Debian ومرايا الأمان من `config/live-build.conf`، ويتحقق `scripts/check-live-build.sh` من دعم نسخة الأداة للخيارات المطلوبة قبل البناء. يجهّز live-build مدخلي BIOS وUEFI، ثم يفحص `verify-iso.sh` فهرس الإقلاع بعد إنتاج ISO. لا يبدأ السكربت بتقسيم أي قرص. فحص الفهرس لا يغني عن تجربة USB على جهاز فعلي.

## واجهة Mirape

Mirape هي جلسة سطح المكتب الافتراضية: سطح المكتب واللوحة وقائمة التطبيقات والبحث والإعدادات من ملفات المشروع. الواجهة مترجمة للإنجليزية والفرنسية والعربية، مع اتجاه RTL للعربية، وتحميل أسماء `.desktop` المحلية. يوفر الإقلاع تخطيطات فرنسية وعربية وإنجليزية (US)، مع التبديل بينها عبر Alt+Shift. لا تُضمّن حزم XFCE. يستخدم Openbox كمدير نوافذ لتطبيقات X11 التقليدية، وتستخدم الجلسة Xorg وLightDM.

## توصيف العتاد والمتجر

`mira-profile detect --json` يقرأ RAM الفعلية (ويحدّها بحد cgroup إن وجد)، الأنوية المتاحة، المساحة الحرة في `/`، معمارية dpkg، وتفعيل i386. التصنيف حسب RAM فقط: أقل من 4096 MiB Lite، من 4096 إلى 8192 MiB Balanced، وأكثر من 8192 MiB Full. المتجر يضيف قيود CPU والمساحة إلى توصية التطبيقات؛ `mira-store profile set auto|lite|balanced|full` يحفظ اختيار المستخدم. هذا التغيير يضبط توصيات المتجر ولا يثبت أو يحذف البرامج في ISO الحالي.
`mira-profile detect --json` يقرأ RAM الفعلية (ويحدّها بحد cgroup إن وجد)، الأنوية المتاحة، المساحة الحرة في `/`، معمارية dpkg، وقدرة CPU على 32-bit وحالة تفعيل i386. التصنيف حسب RAM فقط: أقل من 4096 MiB Lite، من 4096 إلى 8192 MiB Balanced، وما فوق 8192 MiB Full. توصية التطبيقات Full تتطلب أيضًا 4 أنوية و20 GiB مساحة حرة، وBalanced تتطلب نواتين و5 GiB؛ ويمكن استعراض كل التطبيقات دون التصفية. `mira-store profile set auto|lite|balanced|full` يحفظ override للمستخدم. هذا التغيير يضبط توصيات المتجر ولا يثبت أو يحذف البرامج في ISO الحالي.

شغّل `python3 scripts/test-mira-profile.py` للتحقق بقيم mock عند حدود الفئات وباختبار override يدوي. هذه اختبارات منطق محلي ولا تقيس عتاد USB الفعلي.

## Wine

صور Balanced وFull تتضمن Wine وWinetricks وخطوط Wine؛ hook chroot يضيف معمارية i386 ومكتبات wine32 والصوت. ينشئ `mira-wine --setup` prefix `win64` للمستخدم، ويمكن فتح ملفات `.exe` من مدير الملفات بعد تأكيد التحذير. كثير من برامج Win32/Win64 تعمل، لكن Wine ليس Windows ولا sandbox؛ البرامج تستخدم صلاحيات المستخدم. برامج DRM أو anti-cheat أو التعريفات منخفضة المستوى قد لا تعمل، وبعض البرامج تحتاج runtimes عبر Winetricks. حساب Live غير إداري؛ تثبيت APT يتطلب مسؤولًا مخولًا عبر PolicyKit.

## إنشاء USB

استخدم أداة موثوقة لكتابة ISO على USB؛ الكتابة تمسح محتويات USB المختار. أقلع الجهاز من USB. ينشئ `live-config` المستخدم `mira` أثناء الإقلاع، ويستخدم `noroot` لمنع منحه صلاحيات sudo وPolicyKit إدارية تلقائيًا، ثم ينفذ ترتيب systemd الإضافي `After=live-config.service` قبل أن يسجل LightDM الدخول تلقائيًا إلى جلسة Mirape. ابدأ بتجربة Live ولا تثبّت على القرص الداخلي قبل اختبار العتاد والنسخ الاحتياطي.

## تشخيص الإقلاع

إذا ظهرت شاشة الدخول بدل Mirape، اختر جلسة **Mirape** من قائمة الجلسات. بعد الدخول، راجع `~/.cache/miraos/logs/mirape-session.log`. إذا لم يظهر LightDM أصلًا، افحص سجل `journalctl -b -u lightdm` من طرفية نصية أو وضع الاسترداد. فحص `scripts/check-boot.sh` يفحص إعدادات المصدر، ولا يستطيع إثبات توافق Firmware أو تعريفات جهازك.

## الحدود التقنية

MIRAOS يستخدم Linux kernel/systemd وXorg من Debian. Mirape واجهة سطح مكتب خاصة بالمشروع وليست نواة أو Wayland compositor مستقلًا بعد. MIRA Store يعتمد Flatpak، وMIRA Browser يستخدم Firefox ESR، وMIRA AI اختياري عبر Ollama.

## ملفات Hardware Profile

`mira-profile detect --json` يقرأ RAM المتاحة (مع مراعاة حد cgroup إن وجد)، الأنوية المسموحة، المساحة الحرة في `/`، معمارية dpkg، وهل i386 مفعّل. التصنيف RAM فقط: أقل من 4096 MiB Lite، من 4096 إلى 8192 MiB Balanced، وما فوق 8192 MiB Full. نفّذ `python3 scripts/test-mira-profile.py` لاختبار الحدود والقيم المحاكية. `mira-store profile set auto|lite|balanced|full` يحفظ override للمستخدم؛ ذلك يغير التوصيات فقط ولا يثبت الحزم.

## Wine

Balanced وFull يضيفان Wine وWinetricks إلى قوائم الصورة. hook chroot يفعّل i386 ويثبت `wine32:i386` ومكتبات الصوت، بينما Lite يتخطى Wine. `mira-wine` ينشئ prefix `win64` عند أول تشغيل ويربط ملفات `.exe` بمشغل يطلب تأكيدًا. برامج Wine غير معزولة عن ملفات المستخدم؛ دعم برامج تعتمد على DRM أو anti-cheat أو تعريفات Windows غير مضمون، وقد تحتاج بعض التطبيقات إلى مكونات إضافية من Winetricks. عمليات apt من المتجر تتطلب مصادقة مسؤول، وحساب Live غير إداري افتراضيًا.
