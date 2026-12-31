#!/usr/bin/env bash
# The installer of RuneWM, for Arch Linux and its family:
#
#   curl -fsSL https://raw.githubusercontent.com/xuefeng1331/RuneWM/main/install.sh | bash
#
# It looks at the computer, asks what you want, and says what it is going to do. Nothing is changed before you agree.
# Everything is a normal package, so `sudo pacman -R runewm` takes it away again.
# All of it is in functions, and the last line starts them: half a download does nothing.

REPO=https://github.com/xuefeng1331/RuneWM
LOG=${XDG_STATE_HOME:-$HOME/.local/state}/runewm/install.log
WIDE=76

# ---- what the parts are: name | on or off | packages | words

PARTS=(
	"cjk|on|noto-fonts-cjk|Chinese, Japanese and Korean letters"
	"sound|on|wireplumber pipewire-pulse playerctl|Sound, and the play and pause keys"
	"shots|on|grim slurp wl-clipboard libnotify xdg-user-dirs|Screenshots"
	"dialogs|on|xdg-desktop-portal xdg-desktop-portal-gtk|File dialogs, and sharing the screen"
	"pictures|on|imagemagick librsvg|Your own pictures as wallpaper"
	"power|on|power-profiles-daemon|Power saver, balanced, performance"
	"account|on|accountsservice|Your name and picture"
	"terminal|on|kitty|A terminal: kitty"
	"browser|on|chromium|A browser: Chromium"
	"files|on|dolphin|A file manager: Dolphin"
	"typing|off|fcitx5 fcitx5-gtk fcitx5-qt fcitx5-configtool fcitx5-unikey fcitx5-chinese-addons fcitx5-mozc|Typing Vietnamese, Chinese and Japanese"
)

# ---- drawing

colors() {
	FINE=
	if [ -n "${NO_COLOR:-}" ]; then
		gold='' red='' ice='' text='' dim='' bold='' off='' mark=''
	elif [[ ${COLORTERM:-} == *truecolor* || ${COLORTERM:-} == *24bit* ]]; then
		gold=$'\e[38;2;229;175;60m' red=$'\e[38;2;224;69;58m' ice=$'\e[38;2;159;216;255m' text=$'\e[38;2;214;224;238m' dim=$'\e[38;2;117;132;159m'
		bold=$'\e[1m' off=$'\e[0m' mark=$'\e[48;2;34;48;74m' FINE=1
	else
		gold=$'\e[33m' red=$'\e[31m' ice=$'\e[36m' text='' dim=$'\e[2m' bold=$'\e[1m' off=$'\e[0m' mark=$'\e[7m'
	fi
	# the plain console has no runes, and neither has a system without a font for them
	runes='abcdefghijklmnopqrstuvwxyz' magic='#%&*+=@$' side='|' yes='x' no=' ' tick='+' dot='-' cross='!'
	[[ $(locale charmap 2>/dev/null) == UTF-8 && ${TERM:-} != linux ]] || return 0
	yes='●' no='○' tick='✓' dot='·' cross='✗' side='│' magic='░▒▓/\|<>'
	command -v fc-list >/dev/null && [ -n "$(fc-list ':charset=16b1' family 2>/dev/null)" ] || return 0
	runes='ᚠᚢᚦᚨᚱᚲᚷᚹᚺᚾᛁᛃᛇᛈᛉᛊᛏᛒᛖᛗᛚᛜᛞᛟ' magic=$runes side='ᛁ'
}

# how many letters can be seen
seen() {
	local all=$1 plain=
	while [[ $all == *$'\e['* ]]; do
		plain+=${all%%$'\e['*} all=${all#*$'\e['} all=${all#*m}
	done
	plain+=$all
	SEEN=${#plain}
}

# one line in the frame
put() {
	seen "$1"
	local room=$((WIDE - 6 - SEEN))
	((room > 0)) || room=0
	printf -v room '%*s' "$room" ''
	PAGE+="$LEFT$dim$gold$side$off  $1$off$room  $dim$gold$side$off"$'\e[K\n'
}

border() {
	local out='' i
	for ((i = 0; i < WIDE; i++)); do out+=${runes:i % ${#runes}:1}; done
	PAGE+="$LEFT$dim$gold$out$off"$'\e[K\n'
}

size() {
	read -r ROWS COLS < <(stty size <&3 2>/dev/null)
	[ "${ROWS:-0}" -gt 0 ] || ROWS=24 COLS=80
	local far=$(((COLS - WIDE) / 2))
	((far > 0)) || far=0
	printf -v LEFT '%*s' "$far" ''
	# a bit above the middle, where the eye expects it
	TOP=$(((ROWS - 26) / 3))
	((TOP > 0)) || TOP=0
}

# a page: the title, what the function `$2` puts there, and the keys
page() {
	local title=$1 keys=$3
	local i
	PAGE=$'\e[H'
	for ((i = 0; i < TOP; i++)); do PAGE+=$'\e[K\n'; done
	border
	put ''
	put "$bold$ice$title"
	put ''
	"$2"
	put ''
	put "$dim$keys"
	border
	printf '%s\e[J' "$PAGE"
}

# the title comes out of runes, once per page
arrive() {
	local title=$1 at i out
	for ((at = 0; at <= ${#title} + 5; at += 3)); do
		out=''
		for ((i = 0; i < ${#title}; i++)); do
			if ((i < at - 5)) || [ "${title:i:1}" = ' ' ]; then out+=${title:i:1}; else out+=${magic:RANDOM % ${#magic}:1}; fi
		done
		page "$out" "$2" "$3"
		sleep 0.02
	done
}

# the next key; nothing after half a second, so a window of another size is noticed
key() {
	local rest
	KEY=
	IFS= read -rsn1 -t 0.5 -u 3 KEY || { KEY=nothing; return; }
	case $KEY in
		'') KEY=enter ;;
		' ') KEY=space ;;
		$'\x7f' | $'\b') KEY=back ;;
		q | Q) KEY=stop ;;
		k) KEY=up ;;
		j) KEY=down ;;
		$'\e')
			IFS= read -rsn2 -t 0.05 -u 3 rest
			case $rest in
				'[A' | OA) KEY=up ;;
				'[B' | OB) KEY=down ;;
				'[C' | OC) KEY=right ;;
				'[D' | OD) KEY=back ;;
				'') KEY=stop ;;
				*) KEY=nothing ;;
			esac ;;
	esac
}

# shows a page until a key does something: ask TITLE BODY KEYS HANDLER
ask() {
	local before=
	size
	arrive "$1" "$2" "$3"
	while :; do
		size
		if ((ROWS < 24 || COLS < WIDE)); then
			printf '\e[H\e[JPlease make this window a bit bigger.\n'
		else
			page "$1" "$2" "$3"
		fi
		before=$ROWS.$COLS
		while :; do
			key
			[ "$KEY" = nothing ] || break
			size
			[ "$before" = "$ROWS.$COLS" ] || break
		done
		[ "$KEY" = nothing ] && continue
		[ "$KEY" = stop ] && nothing_done
		"$4" && return 0
	done
}

screen_on() {
	[ -n "$ON" ] && return
	ON=1
	printf '\e[?1049h\e[?25l\e[H\e[J' >&4
}

screen_off() {
	[ -n "$ON" ] || return 0
	ON=
	printf '\e[0m\e[?25h\e[?1049l' >&4
}

say() { printf '%s\n' "$1$off"; }

nothing_done() {
	screen_off
	say "Stopped. Nothing was changed."
	exit 130
}

fail() {
	screen_off
	say "$red$cross$off $1" >&2
	shift
	local line
	for line; do say "  $line" >&2; done
	exit 1
}

# ---- looking around

look() {
	local id like card
	SYSTEM='' LOGIN='' CARD='' CARD_NOTE='' ROOT=sudo
	SYSTEM=$(. /etc/os-release 2>/dev/null && echo "${PRETTY_NAME:-$NAME}")
	id=$(. /etc/os-release 2>/dev/null && echo "${ID:-} ${ID_LIKE:-}")
	if ! command -v pacman >/dev/null || [[ " $id " != *" arch "* ]]; then
		fail "This installer knows Arch Linux and its family: CachyOS, EndeavourOS and the like." \
			"This is ${SYSTEM:-something else}. RuneWM can be built here by hand:" "$REPO/blob/main/wiki/Installation.md"
	fi
	[ "$(uname -m)" = x86_64 ] || fail "There is no package for $(uname -m) yet, only for x86_64."
	[ -d /run/systemd/system ] || [ -n "$YES" ] || fail "RuneWM needs systemd, and this system doesn't run it."
	if [ "$(id -u)" = 0 ]; then
		ROOT=
	elif ! command -v sudo >/dev/null; then
		fail "This needs sudo. Install it, or start the installer as root."
	fi

	for card in /sys/class/drm/card*/device; do
		[ -r "$card/vendor" ] || continue
		case $(<"$card/vendor") in
			0x10de) CARD+=" NVIDIA" ;;
			0x1002) CARD+=" AMD" ;;
			0x8086) CARD+=" Intel" ;;
			*) CARD+=" other" ;;
		esac
	done
	CARD=${CARD# } CARD=${CARD// / + }
	[ -n "$CARD" ] || CARD_NOTE="No graphics driver was found. RuneWM needs one."
	if [ -e /sys/module/nvidia_drm/parameters/modeset ] && [ "$(cat /sys/module/nvidia_drm/parameters/modeset 2>/dev/null)" = N ]; then
		CARD_NOTE="Your NVIDIA driver needs nvidia_drm.modeset=1 as a kernel option."
	fi

	LOGIN=$(basename "$(readlink /etc/systemd/system/display-manager.service)" .service)
	LOGIN_NAME=${LOGIN:-the text console}
	THERE=$(pacman -Q runewm 2>/dev/null | cut -d' ' -f2)
	if [ -z "$THERE" ] && [ -e /usr/bin/runewm ]; then
		fail "RuneWM is here already, but it was installed by hand." "Do this in its folder first, then start the installer again: sudo make uninstall"
	fi
}

# which package is the newest
newest() {
	if [ -n "${RUNEWM_PACKAGE:-}" ]; then
		[ -r "$RUNEWM_PACKAGE" ] || fail "There is no file $RUNEWM_PACKAGE."
		VERSION=$(pacman -Qp "$RUNEWM_PACKAGE" 2>/dev/null | cut -d' ' -f2)
		VERSION=${VERSION%-*}
		return
	fi
	command -v curl >/dev/null || fail "This needs curl."
	VERSION=$(curl -fsSLI -m 20 -o /dev/null -w '%{url_effective}' "$REPO/releases/latest" 2>/dev/null)
	VERSION=${VERSION##*/v}
	[[ $VERSION =~ ^[0-9]+(\.[0-9]+)+$ ]] || fail "GitHub doesn't answer. Check your connection and try again."
}

has() { pacman -T "$@" >/dev/null 2>&1; }

# what is there already isn't asked for, and nothing gets a rival
sort_parts() {
	local part name on packages words program
	NAMES=() STATES=() PACKAGES=() WORDS=()
	for part in "${PARTS[@]}"; do
		IFS='|' read -r name on packages words <<<"$part"
		case $name in
			sound) pacman -Q pulseaudio >/dev/null 2>&1 && packages=${packages/pipewire-pulse /} ;;
			power) pacman -Q tlp tuned-ppd 2>/dev/null | grep -q . && continue ;;
			terminal) for program in foot alacritty ghostty wezterm konsole gnome-terminal xterm; do command -v $program >/dev/null && continue 2; done ;;
			browser) for program in firefox brave google-chrome-stable zen-browser librewolf vivaldi; do command -v $program >/dev/null && continue 2; done ;;
			files) for program in nautilus thunar nemo pcmanfm-qt pcmanfm; do command -v $program >/dev/null && continue 2; done ;;
		esac
		# shellcheck disable=SC2086
		has $packages && on=there
		NAMES+=("$name") STATES+=("$on") PACKAGES+=("$packages") WORDS+=("$words")
	done
}

wanted() {
	local i
	WANTED=()
	for i in "${!NAMES[@]}"; do
		# shellcheck disable=SC2206
		[ "${STATES[i]}" = on ] && WANTED+=(${PACKAGES[i]})
	done
	# only what isn't there yet
	if ((${#WANTED[@]})); then mapfile -t WANTED < <(pacman -T "${WANTED[@]}"); fi
}

# ---- the pages

ROCK='            *%%@@@@+%%*#**#*
        @@@@@@@@@@@:.#*%@@@#=*=+
       @@@@@@@@@@-#%%#--@@%@*++===
      @@@@@@@@@-#%@@@@%#:@@@#+=+=+*
     @@@@@@@@-#%@@%@@%@@%#-@#+#*+++
     @@@@@@--%@@%@#@@#@#@@%#:*==--==
     *@@@--%@@%@@-#@@#%*#%@@%%#+*@*+
    @@@@@--#%#@@@.#@@##-:%#%%@*=*--=
    %@@@@@@@@@@@@:#@@#*=*+*@@+=+#%#+
    #%@@@@##%%@@@:#@@#%+=--::--=#*=-
    @@@@@@#@@%%@#.#@@#@=--=++=-*##=-
     @@@@@%#%%%#*.#@@##:=+#+**#*==-:
     #@@@**#@@*+#:#@@#%=+*#*=+--...
      -==+%%%###*.#@@#%++++=:---=-.
      :=*+*+---::.#@@#*++#%=.+#*-.
       *%+----:-=:#%%#=:-+=-.-++::'
# where the rune is on each line: from, how many
CUT=("0 0" "0 0" "18 4" "16 8" "14 12" "13 4,18 4,23 5" "11 4,18 4,25 4" "11 3,18 4,27 2" "18 4" "18 4" "18 4" "18 4" "18 4" "18 4" "18 4" "18 4")

# The rock in gold and the rune in red, darker where the letters are thinner. Two neighbors never have quite the same color,
# because many fonts would melt them together then.
carve() {
	local lines=() cut part from many i at line letter shade red_too out
	mapfile -t lines <<<"$ROCK"
	CARVED=()
	for i in "${!lines[@]}"; do
		line=${lines[i]} out=
		IFS=, read -ra cut <<<"${CUT[i]}"
		for ((at = 0; at < ${#line}; at++)); do
			letter=${line:at:1}
			if [ "$letter" = ' ' ]; then out+=' '; continue; fi
			red_too=
			for part in "${cut[@]}"; do
				read -r from many <<<"$part"
				((at >= from && at < from + many)) && red_too=1
			done
			case $letter in '@') shade=100 ;; '%') shade=92 ;; '#') shade=84 ;; '*') shade=72 ;; '+') shade=64 ;; '=') shade=56 ;; *) shade=46 ;; esac
			((shade -= at % 2 * 5))
			if [ -z "$FINE" ]; then
				if [ -n "$red_too" ]; then out+=$red$letter; else out+=$gold$letter; fi
			elif [ -n "$red_too" ]; then printf -v out '%s\e[38;2;%d;%d;%dm%s' "$out" $((238 * shade / 100)) $((66 * shade / 100)) $((54 * shade / 100)) "$letter"
			else printf -v out '%s\e[38;2;%d;%d;%dm%s' "$out" $((255 * shade / 100)) $((214 * shade / 100)) $((110 * shade / 100)) "$letter"; fi
		done
		printf -v line '%*s' $((40 - ${#line})) ''
		CARVED[i]=$out$off$line
	done
}

welcome_body() {
	local facts=() i
	((${#CARVED[@]})) || carve
	facts[1]="${bold}RuneWM $VERSION"
	facts[2]="${dim}A window manager with"
	facts[3]="${dim}letters in its blood"
	facts[5]="$dim    System  $off$text${SYSTEM:0:22}"
	facts[6]="$dim  Graphics  $off$text${CARD:-none found}"
	facts[7]="$dim  Login by  $off$text${LOGIN_NAME:0:22}"
	facts[8]="$dim    RuneWM  $off$text${THERE:-not here yet}"
	facts[10]="${dim}Your files and your other"
	facts[11]="${dim}desktops stay as they are."
	facts[13]="${dim}Nothing happens before"
	facts[14]="${dim}you agree."
	for i in "${!CARVED[@]}"; do put "${CARVED[i]}${facts[i]:-}"; done
	[ -z "$CARD_NOTE" ] || put "$red$cross $CARD_NOTE"
}

welcome_key() { [ "$KEY" = enter ] || [ "$KEY" = right ]; }

parts_body() {
	local i box row
	put "${dim}RuneWM itself always comes along. These make more of it work."
	put ''
	for i in "${!NAMES[@]}"; do
		case ${STATES[i]} in
			on) box="$ice[$yes]$off$text" ;;
			off) box="$dim[$no]$off$text" ;;
			there) box="$dim $tick " ;;
		esac
		row=" $box ${WORDS[i]}"
		[ "${STATES[i]}" = there ] && row+="  (you have it)"
		if [ "$i" = "$AT" ]; then row="$gold>$off$row"; else row=" $row"; fi
		put "$row"
	done
}

parts_key() {
	case $KEY in
		up) ((AT = (AT + ${#NAMES[@]} - 1) % ${#NAMES[@]})) ;;
		down) ((AT = (AT + 1) % ${#NAMES[@]})) ;;
		space) case ${STATES[AT]} in on) STATES[AT]=off ;; off) STATES[AT]=on ;; esac ;;
		back) GO=-1; return 0 ;;
		enter | right) return 0 ;;
	esac
	return 1
}

login_body() {
	local i row words=("Keep $LOGIN_NAME" "RuneWM's login screen")
	local more=("Nothing changes there. You pick RuneWM in its list." "Who you are, which desktop, how much power. In runes.")
	[ -n "$LOGIN" ] || more[0]="You log in as usual, then type: runewm"
	put "${dim}What do you want to see when the computer has started?"
	put ''
	for i in 0 1; do
		if [ "$AT" = "$i" ]; then row="$gold>$off $ice($yes)$off$bold ${words[i]}"; else row="  $dim($no)$off$text ${words[i]}"; fi
		put "$row"
		put "      $dim${more[i]}"
		put ''
	done
	put "${dim}You can change your mind later: in the settings on the page Account,"
	put "${dim}or with  sudo runewm-login use  and  sudo runewm-login leave"
}

login_key() {
	case $KEY in
		up | down | space) ((AT = 1 - AT)) ;;
		back) GO=-1; return 0 ;;
		enter | right) return 0 ;;
	esac
	return 1
}

plan_body() {
	local line='' name
	put "${ice}1$off$text  Install RuneWM $VERSION${THERE:+ over $THERE}"
	if ((${#WANTED[@]})); then
		put "${ice}2$off$text  Install these from your system's own packages:"
		for name in "${WANTED[@]}"; do
			if ((${#line} + ${#name} > 62)); then put "   $dim$line"; line=''; fi
			line+="$name "
		done
		put "   $dim$line"
	else
		put "${ice}2$off$text  No other packages, you have them all"
	fi
	if [ "$OUR_LOGIN" = 1 ]; then
		put "${ice}3$off$text  Start the computer with RuneWM's login screen"
		put "   ${dim}instead of $LOGIN_NAME. The way back: sudo runewm-login leave"
	else
		put "${ice}3$off$text  Leave the login as it is: $LOGIN_NAME"
	fi
	put ''
	put "${dim}If your list of packages is old, the whole system is updated as well."
	put "${dim}Arch wants it that way. You may be asked for your password now."
	put ''
	if [ "$AT" = 0 ]; then put "$gold>$off$mark$bold  Install  $off    Go back"; else put "   Install  $gold>$off$mark$bold  Go back  $off"; fi
}

plan_key() {
	case $KEY in
		up | down | space | right) ((AT = 1 - AT)) ;;
		back) GO=-1; return 0 ;;
		enter) ((AT == 0)) || GO=-1; return 0 ;;
	esac
	return 1
}

end_body() {
	if [ "$OUR_LOGIN" = 1 ]; then
		put "${text}After a restart you see RuneWM's login screen. RuneWM is in its list."
	elif [ -n "$LOGIN" ]; then
		put "${text}After a restart, pick RuneWM in the list of $LOGIN_NAME."
	else
		put "${text}After a restart, log in and type: runewm"
	fi
	put ''
	put "${dim}The first keys to know:"
	put ''
	put "  ${ice}Super+Enter$off$text         a terminal"
	put "  ${ice}Super+Space$off$text         start an app"
	put "  ${ice}Super+comma$off$text         settings, and that's where the fun is"
	put "  ${ice}Ctrl+Alt+Backspace$off$text  leave RuneWM"
	put ''
	put "${dim}It's yours to carve. As it comes, it's only a rock."
	put ''
	if [ "$AT" = 0 ]; then put "$gold>$off$mark$bold  Restart now  $off    Later"; else put "   Restart now  $gold>$off$mark$bold  Later  $off"; fi
}

end_key() {
	case $KEY in
		up | down | space | right | back) ((AT = 1 - AT)) ;;
		enter) return 0 ;;
	esac
	return 1
}

# ---- doing it

# one line that says what is going on, while everything else goes to the log
step() {
	local words=$1 pid i=0 last
	shift
	printf '\n== %s\n$ %s\n' "$words" "$*" >>"$LOG"
	"$@" >>"$LOG" 2>&1 </dev/null &
	pid=$!
	if [ -t 1 ]; then
		while kill -0 $pid 2>/dev/null; do
			last=$(tail -n 1 "$LOG" | tr -d '\000-\037')
			printf '\r\e[K%s %s  %s' "$gold${magic:i++ % ${#magic}:1}$off" "$words" "$dim${last:0:$((COLS > 60 ? COLS - ${#words} - 8 : 0))}$off"
			sleep 0.1
		done
		printf '\r\e[K'
	fi
	if wait $pid; then say "$ice$tick$off $words"; return 0; fi
	say "$red$cross$off $words"
	return 1
}

broken() {
	say ''
	tail -n 12 "$LOG" | sed 's/^/    /'
	fail "$1" "Everything it did is in $LOG" "Nothing is half done: what isn't installed is just not there."
}

pac() {
	# fresh lists first, if they are too old for what we want
	if step "$1" $ROOT pacman "${@:2}" --needed --noconfirm; then return 0; fi
	grep -qE "404|failed to retrieve|failed retrieving|does not exist|target not found|unresolvable|could not satisfy|could not find" <(tail -n 40 "$LOG") || return 1
	step "Updating the system, the list of packages was too old" $ROOT pacman -Syu --noconfirm && step "$1, once more" $ROOT pacman "${@:2}" --needed --noconfirm
}

get_package() {
	local name=runewm-$VERSION-1-x86_64.pkg.tar.zst
	if [ -n "${RUNEWM_PACKAGE:-}" ]; then
		FILE=$(readlink -f "$RUNEWM_PACKAGE")
		return
	fi
	FILE=$TMP/$name
	step "Getting RuneWM $VERSION" curl -fL --retry 3 -o "$FILE" "$REPO/releases/download/v$VERSION/$name" -o "$FILE.sha256" "$REPO/releases/download/v$VERSION/$name.sha256" \
		|| broken "The download didn't work. A new version needs a few minutes until its package is there."
	(cd "$TMP" && sha256sum -c --quiet "$name.sha256") >>"$LOG" 2>&1 || broken "The download is damaged. Try again."
}

work() {
	if [ -n "$ROOT" ]; then
		sudo -v <&3 || fail "Without your password nothing can be installed. Nothing was changed."
		# it doesn't ask again in the middle
		while sleep 50; do sudo -n true 2>/dev/null || exit; done &
		AWAKE=$!
	fi
	get_package
	if ((${#WANTED[@]})); then
		pac "Installing ${#WANTED[@]} packages" -S "${WANTED[@]}" || broken "Some packages couldn't be installed."
	fi
	pac "Installing RuneWM" -U "$FILE" || broken "RuneWM couldn't be installed."
	if ! runewm --version >>"$LOG" 2>&1; then
		step "Updating the system, RuneWM needs newer parts of it" $ROOT pacman -Syu --noconfirm
		runewm --version >>"$LOG" 2>&1 || broken "RuneWM is installed, but it doesn't start here."
	fi
	if [ "$OUR_LOGIN" = 1 ]; then
		step "Setting up the login screen" $ROOT runewm-login use || broken "The login screen couldn't be set up. $LOGIN_NAME is still there."
	fi
}

clean_up() {
	screen_off
	[ -z "$AWAKE" ] || kill "$AWAKE" 2>/dev/null
	[ -z "$TMP" ] || command rm -rf -- "$TMP"
}

main() {
	local at=0
	YES='' ON='' AWAKE='' TMP='' OUR_LOGIN=0 AT=0 GO=1
	case ${1:-} in
		'') ;;
		--yes | -y) YES=1 ;;
		*)
			echo "RuneWM's installer. Without anything it asks; with --yes it takes the usual parts and keeps your login."
			[[ $1 == --help || $1 == -h ]] && exit 0 || exit 2 ;;
	esac
	exec 4>&1
	# the script itself may come in on the standard input
	if [ -n "$YES" ]; then exec 3</dev/null; elif ! { exec 3</dev/tty; } 2>/dev/null; then
		fail "There is nobody to ask here. With --yes it takes the usual parts."
	fi
	colors
	size
	look
	newest
	sort_parts
	trap clean_up EXIT
	trap 'exit 130' INT TERM HUP
	TMP=$(mktemp -d) || fail "There is no room for temporary files."
	chmod 755 "$TMP"
	mkdir -p "$(dirname "$LOG")" && : >"$LOG" || fail "Can't write to $LOG"

	if [ -z "$YES" ]; then
		screen_on
		while ((at < 4)); do
			GO=1
			case $at in
				0) ask "Welcome" welcome_body "Enter go on   Q stop" welcome_key ;;
				1) AT=0; ask "What do you want to have?" parts_body "Up/Down move   Space on or off   Enter go on   Left back   Q stop" parts_key ;;
				2)
					if [ "$LOGIN" = runewm-login ]; then OUR_LOGIN=0
					else AT=$OUR_LOGIN; ask "How do you want to log in?" login_body "Up/Down choose   Enter go on   Left back   Q stop" login_key; OUR_LOGIN=$AT; fi ;;
				3) wanted; AT=0; ask "This is going to happen" plan_body "Space choose   Enter take it   Left back   Q stop" plan_key ;;
			esac
			((at += GO))
			# there is nothing to ask on the login page, so going back goes over it
			[ "$GO.$at.$LOGIN" = "-1.2.runewm-login" ] && at=1
		done
		screen_off
	else
		wanted
	fi

	say ''
	say "$bold${gold}RuneWM $VERSION"
	work
	say ''
	if [ -n "$YES" ]; then
		say "Done. Pick RuneWM when you log in, or type runewm on a text console."
		return
	fi
	sleep 1
	screen_on
	AT=1
	# Q means later here
	nothing_done() { AT=1; screen_off; say "Done. RuneWM is there when you log in again."; exit 0; }
	ask "RuneWM is here" end_body "Space choose   Enter take it" end_key
	screen_off
	say "Done. RuneWM is there when you log in again."
	[ "$AT" = 0 ] && systemctl reboot
	return 0
}

main "$@"
