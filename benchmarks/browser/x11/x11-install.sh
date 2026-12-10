echo https://dl-cdn.alpinelinux.org/alpine/v3.24/community | sudo tee -a /etc/apk/repositories
sudo apk update && sudo apk add xorg-server xf86-video-fbdev xf86-input-evdev xterm twm xeyes xdpyinfo
