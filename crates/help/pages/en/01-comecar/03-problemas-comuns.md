# Common problems
## An app stopped responding
- The pointer turns into a spinning disc over it. Use Force Quit (Ctrl+Alt+Esc) to close it.
## No sound
- Check that sound isn’t muted in the menu bar icon and in Preferences ▸ Sound ▸ Output.
## No network
- Open Preferences ▸ Network and look at each interface’s light; Wi-Fi turned off shows in red.
## The computer is slow
- In Preferences ▸ Appearance, turn on Reduce effects: animations become almost instant.
- The Monitor app shows the apps that use the most memory and processor.
## Black screen after installing the NVIDIA driver
- The driver needs its display mode on (modeset) and the pieces that connect the screen to the card (GBM and EGL for Wayland). Update Glove from Software Update and install the driver again in Drivers, Codecs and Tools, or open a text console with Ctrl+Alt+F3 and run:
- sudo sh -c "printf 'options nvidia-drm modeset=1 fbdev=1\noptions nvidia-current-drm modeset=1 fbdev=1\n' > /etc/modprobe.d/glove-nvidia.conf"
- sudo apt install libnvidia-allocator1 libegl-nvidia0 libnvidia-egl-gbm1 libnvidia-egl-wayland1
- sudo update-initramfs -u, then sudo reboot.
## See what happened
- The Logs app shows the Glove session log and the system log.
