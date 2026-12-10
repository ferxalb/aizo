cd /work
sudo sh -c 'Xorg :0 -config /work/xorg.conf -noreset -logfile /work/Xorg.log >/work/Xorg.out 2>&1 &'
sleep 8
export DISPLAY=:0
xdpyinfo 2>&1 | head -12
twm >/work/twm.log 2>&1 &
xterm -geometry 60x12+20+20 -e sh -c 'echo hello-from-xterm; uname -m; sleep 600' >/work/xterm.log 2>&1 &
xeyes -geometry 150x100+500+300 >/work/xeyes.log 2>&1 &
sleep 10
