#!/bin/bash
# The real sudo with the files of Glove (inside box.sh, with SUDO=1 and PASSWD with uid 1000):
# sudo -A takes the question only from the programs of Glove, the authorization stays in the
# process that asked, and sudo -S and the others are as before.
D=/run/dbus/glove; bad=0
check() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: [$2] and not [$3]"; bad=1; fi; }
cat >"$D/ask" <<'END'
#!/bin/sh
echo "$1" >>/run/dbus/glove/asked
case "$1" in *glove-auth-method*) echo password ;; *) cat /run/dbus/glove/says ;; esac
END
chmod 755 "$D/ask"; export SUDO_ASKPASS=$D/ask; echo glove >"$D/says"
asked() { grep -c "$1" "$D/asked" 2>/dev/null; : >"$D/asked"; }
mkdir -p "$D/q"; cp /bin/bash "$D/q/glove-auth"; : >"$D/asked"
check "Glove: the password, authorization and next command" "$("$D/q/glove-auth" -c 'sudo -A echo one; sudo -n echo two; :' 2>&1)" $'one\ntwo'
check "Glove: the question came" "$(asked glove-auth-method)" 1
check "it is not of another process" "$(sudo -n echo no 2>/dev/null)" ""
check "another program: works" "$(bash -c 'sudo -A echo one; :' 2>&1)" one
check "another program: without the question" "$(asked glove-auth-method)" 0
echo no >"$D/says"
check "a wrong password" "$("$D/q/glove-auth" -c 'sudo -A echo one; :' 2>/dev/null)" ""
: >"$D/asked"
check "sudo -S as before" "$(echo glove | sudo -S -k -p '' echo one 2>&1)" one
check "sudo -S: nothing else asked" "$(asked .)" 0
exit $bad
