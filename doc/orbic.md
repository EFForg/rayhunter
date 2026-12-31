# Orbic/Kajeet RC400L

The Orbic RC400L is an inexpensive LTE modem primarily designed for the US market, and the original device for which Rayhunter is developed.

It is also sometimes sold under the brand Kajeet RC400L. This is the exact same hardware and can be treated the same. 

You can buy an Orbic [using bezos
bucks](https://www.amazon.com/Orbic-Verizon-Hotspot-Connect-Enabled/dp/B08N3CHC4Y),
or on [eBay](https://www.ebay.com/sch/i.html?_nkw=orbic+rc400l). You should not
pay more than 30 USD for such a device (without shipping).

[Please check whether the Orbic works in your country](https://www.frequencycheck.com/countries/), and whether the Orbic RC400L supports the right frequency bands for your purpose before buying.

## Supported Bands

| Frequency | Band          |
| ------- | ------------------ |
| 5G (wideband,midband,nationwide)  | n260/n261, n77, n2/5/48/66 |
| 4G |    2/4/5/12/13/48/66       |
| Global & Roaming | n257/n78     |
| Wifi 2.4Ghz | b/g/n |
| Wifi 5Ghz | a/ac/ax |
| Wifi 6 | 🮱 |

## WiFi client mode

The Orbic's QCA6174 radio supports running the hotspot and connecting to an external WiFi network at the same time. See [WiFi Client Mode](./configuration.md#wifi-client-mode) for setup.

## Two kinds of installers

The orbic's installation routine underwent many different changes:

1. The ADB-based shellscript prior to version 0.3.0
2. The Rust-based, ADB-based installer since version 0.3.0
3. Then, starting with 0.6.0, an alternative installer `./installer
   orbic-network` that is supposed to work more reliably, can run over the
   Orbic's WiFi connection and without the need to manually install USB drivers
   on Windows.
4. Starting with 0.8.0, `orbic-network` has been renamed to `orbic`, and the
   old `./installer orbic` is now called `./installer orbic-usb`.
   
It's possible that many tutorials out there still refer to some of the old
installation routines.

## Installing

To get started, follow the [release installation guide](./installing-from-release.md). Then run the installer with the following command:


```bash
# For Orbic:
./installer orbic --admin-password 'mypassword'

# For Kajeet/Smartspot:
./installer orbic --admin-password '$m@rt$p0tc0nf!g'

# Note: the arguments --admin-username 'myusername' and --admin-ip 'mydeviceip'
#       may be required if different from the default.

# Or install over USB if you want ADB and a root shell (not recommended for most users)
./installer orbic-usb
```

* The password is the one used to log in to the device's admin menu. You can reset the password by pressing the button under the back case until the unit restarts.
   * ***Note:*** If you have changed the device username, password, or IP address from their default values, these must be provided as arguments to the installer command above.
* On Verizon Orbic, the default password is the WiFi password.
* On Kajeet/Smartspot devices, the default password is `$m@rt$p0tc0nf!g`

The Rayhunter UI will be available at <http://192.168.1.1:8080>.

<a name=shell></a>
## Obtaining a shell

After running the installer, there will not be a root shell and ADB will not be
enabled. Instead, you can use:

```bash
./installer util orbic-shell
```

If you are using an installer prior to 0.7.0 or `orbic-usb` explicitly, you can
obtain a root shell by running `adb shell` or `./installer util shell`. Then,
inside of that shell you can run `/bin/rootshell` to obtain "fakeroot."

## Changing the boot animation

The boot animation is a 128x128 GIF compiled into `/usr/bin/qt_daemon` as the Qt
resource `:/image/boot/poweron.gif` (78 frames, 21463 bytes). The script in
`tools/orbic-boot-animation/` swaps it in place for the Rayhunter orca:

```bash
adb pull /usr/bin/qt_daemon
python3 tools/orbic-boot-animation/patch_boot_logo.py qt_daemon
adb push qt_daemon /tmp/qt_daemon
adb shell '/bin/rootshell -c "cp /tmp/qt_daemon /usr/bin/qt_daemon && sync"'
adb reboot
```

The Qt resource table stores the GIF's byte length, so the replacement has to be
the same size; the bundled GIF is padded with a GIF comment block to match.
Pass `--gif your.gif` to use a different 128x128 GIF (it must not be larger than
the stock animation), and `--restore` to put the original back. The script keeps
a `qt_daemon.orig` backup next to the binary.
