set -eu
adb=/home/user/android/platform-tools/adb
"$adb" wait-for-device
for i in $(seq 1 120); do [ "$("$adb" shell getprop sys.boot_completed | tr -d '\r')" = 1 ] && break; sleep 1; done
"$adb" install -r /tmp/stack.apk
"$adb" shell wm density 160
"$adb" shell settings put system font_scale 1
"$adb" shell input keyevent 82
"$adb" shell settings put secure immersive_mode_confirmations confirmed
for size in 390x844 1440x920; do
 w=${size%x*}
 "$adb" shell wm size "$size"
 "$adb" shell am force-stop sh.dui.fixture
 "$adb" shell am start -W -n sh.dui.fixture/.SettingsActivity
 sleep 1
 "$adb" shell uiautomator dump /sdcard/stack.xml >/dev/null
 "$adb" shell cat /sdcard/stack.xml >"android-$w.xml"
 if grep -q 'com.android.systemui:id/ok' "android-$w.xml"; then
    xy=$(python3 -c 'import re,sys,xml.etree.ElementTree as ET; n=next(n for n in ET.parse(sys.argv[1]).iter("node") if n.get("resource-id")=="com.android.systemui:id/ok"); a,b,c,d=map(int,re.findall(r"\d+",n.get("bounds")));print((a+c)//2,(b+d)//2)' "android-$w.xml")
    "$adb" shell input tap $xy
    sleep 1
    "$adb" shell uiautomator dump /sdcard/stack.xml >/dev/null
    "$adb" shell cat /sdcard/stack.xml >"android-$w.xml"
 fi
 grep -q 'Notifications appear' "android-$w.xml"
 "$adb" exec-out screencap -p >"android-$w.png"
done
"$adb" pull /system/fonts/Roboto-Regular.ttf /tmp/android-font.ttf >/dev/null
sha256sum /tmp/android-font.ttf
"$adb" emu kill
