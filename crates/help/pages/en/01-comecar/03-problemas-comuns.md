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
- The driver needs its display mode on (modeset) and the pieces that connect the screen to the card (GBM and EGL for Wayland). Update Glove from Software Update and install the driver again in System Information ▸ Graphics, or open a text console with Ctrl+Alt+F3 and run:
- sudo sh -c "printf 'options nvidia-drm modeset=1 fbdev=1\noptions nvidia-current-drm modeset=1 fbdev=1\n' > /etc/modprobe.d/glove-nvidia.conf"
- sudo apt install libnvidia-allocator1 libegl-nvidia0 libnvidia-egl-gbm1 libnvidia-egl-wayland1
- sudo update-initramfs -u, then sudo reboot.
## Black or broken windows after suspending, with NVIDIA
- When suspending, the NVIDIA driver throws away the memory of the card unless it is asked to keep it. Install the driver again in System Information ▸ Graphics (it brings nvidia-suspend-common and turns the option on), or run:
- sudo apt install nvidia-suspend-common
- sudo sh -c "printf 'options nvidia NVreg_PreserveVideoMemoryAllocations=1 NVreg_TemporaryFilePath=/var/tmp\noptions nvidia-current NVreg_PreserveVideoMemoryAllocations=1 NVreg_TemporaryFilePath=/var/tmp\n' > /etc/modprobe.d/glove-nvidia-suspend.conf"
- sudo update-initramfs -u, then sudo reboot.
## Black images in Jangada, with NVIDIA
- The NVIDIA driver paints the images of pages as black squares. Jangada 2.3.5 or newer paints pages on the processor when the card is NVIDIA; update it from Software Update.
## See what happened
- The Logs app shows the Glove session log and the system log.
