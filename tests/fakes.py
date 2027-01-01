"""Stand-ins for the services behind the bar: networks, Bluetooth, a player, an input method and a program with an icon.
Everything they are asked goes to the file named first; the rest of the words say which ones to play."""
import os, sys, dbus, dbus.service, dbus.mainloop.glib
from gi.repository import GLib

LOG, WHICH = sys.argv[1], sys.argv[2:]
dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
BUS = dbus.SessionBus()
PROPS = "org.freedesktop.DBus.Properties"
later = lambda ms, do: GLib.timeout_add(ms, lambda: (do(), False)[1])


def log(*what):
    with open(LOG, "a") as f:
        print(*what, file=f, flush=True)


class Thing(dbus.service.Object):
    """something with properties"""
    def __init__(self, path, **sides):
        super().__init__(BUS, path)
        self.path, self.sides = path, {k.replace("_", "."): v for k, v in sides.items()}

    @dbus.service.method(PROPS, in_signature="ss", out_signature="v")
    def Get(self, side, name):
        return self.sides[side][name]

    @dbus.service.method(PROPS, in_signature="s", out_signature="a{sv}")
    def GetAll(self, side):
        return dbus.Dictionary(self.sides.get(side, {}), signature="sv")

    @dbus.service.method(PROPS, in_signature="ssv")
    def Set(self, side, name, value):
        log("set", self.path, name, value)
        self.put(side, **{name: value})

    @dbus.service.signal(PROPS, signature="sa{sv}as")
    def PropertiesChanged(self, side, new, old):
        pass

    def put(self, side, **new):
        self.sides[side].update(new)
        self.PropertiesChanged(side, dbus.Dictionary(new, signature="sv"), [])


# ---- networks
NM, ROOT = "org.freedesktop.NetworkManager", "/org/freedesktop/NetworkManager"
O, U = dbus.ObjectPath, dbus.UInt32
paths = lambda all: dbus.Array([O(p) for p in all], signature="o")
raw = lambda text: dbus.ByteArray(text.encode())


class Net(Thing):
    @dbus.service.method(NM, in_signature="ooo", out_signature="o")
    def ActivateConnection(self, saved, device, spot):
        log("activate", saved, spot)
        return net_up(saved, spot)

    @dbus.service.method(NM, in_signature="a{sa{sv}}oo", out_signature="oo")
    def AddAndActivateConnection(self, about, device, spot):
        password = str(about.get("802-11-wireless-security", {}).get("psk", ""))
        name = bytes(all_things[spot].sides[f"{NM}.AccessPoint"]["Ssid"]).decode()
        log("add", name, password)
        path = f"{ROOT}/Settings/{len(saved) + 10}"
        saved[path] = Saved(path, name, "802-11-wireless")
        good = name == "Free" or password == "correct horse"
        return path, net_up(path, spot, good)

    @dbus.service.method(NM, in_signature="o")
    def DeactivateConnection(self, active):
        log("deactivate", active)
        net_down(active)


class Card(Thing):
    @dbus.service.method(f"{NM}.Device")
    def Disconnect(self):
        log("disconnect")
        net_down(f"{ROOT}/ActiveConnection/wifi")

    @dbus.service.method(f"{NM}.Device.Wireless", in_signature="a{sv}")
    def RequestScan(self, how):
        log("scan")


class Saved(dbus.service.Object):
    def __init__(self, path, name, kind):
        super().__init__(BUS, path)
        self.path, self.name, self.kind = path, name, kind

    @dbus.service.method(f"{NM}.Settings.Connection", out_signature="a{sa{sv}}")
    def GetSettings(self):
        about = {"connection": dbus.Dictionary({"id": self.name, "type": self.kind}, signature="sv")}
        if self.kind == "802-11-wireless":
            about[self.kind] = dbus.Dictionary({"ssid": raw(self.name)}, signature="sv")
        return about

    @dbus.service.method(f"{NM}.Settings.Connection")
    def Delete(self):
        log("delete", self.name)
        saved.pop(self.path)
        self.remove_from_connection()
        settings.ConnectionRemoved(self.path)


class Settings(dbus.service.Object):
    @dbus.service.method(f"{NM}.Settings", out_signature="ao")
    def ListConnections(self):
        return paths(saved)

    @dbus.service.signal(f"{NM}.Settings", signature="o")
    def ConnectionRemoved(self, path):
        pass


def net_up(connection, spot, good=True):
    vpn = saved[connection].kind == "vpn"
    path = f"{ROOT}/ActiveConnection/{'vpn' if vpn else 'wifi'}"
    if path in all_things:
        all_things.pop(path).remove_from_connection()
    active = all_things[path] = Thing(path, **{f"{NM}.Connection.Active": {"State": U(1), "Connection": O(connection), "SpecificObject": O(spot)}})
    root.put(NM, ActiveConnections=paths(p for p in all_things if "ActiveConnection" in p))
    if not good:
        later(500, lambda: net_down(path))
        return path
    if not vpn:
        card.put(f"{NM}.Device.Wireless", ActiveAccessPoint=O(spot))
    later(300, lambda: active.put(f"{NM}.Connection.Active", State=U(2)))
    return path


def net_down(path):
    if path in all_things:
        all_things.pop(path).remove_from_connection()
    if path.endswith("wifi"):
        card.put(f"{NM}.Device.Wireless", ActiveAccessPoint=O("/"))
    root.put(NM, ActiveConnections=paths(p for p in all_things if "ActiveConnection" in p))


if "net" in WHICH:
    all_things, spots = {}, []
    saved = {f"{ROOT}/Settings/{i}": Saved(f"{ROOT}/Settings/{i}", *about) for i, about in enumerate([("Home", "802-11-wireless"), ("Work tunnel", "vpn")])}
    settings = Settings(BUS, f"{ROOT}/Settings")
    # name, percent, what it wants: 0x100 a password, 0x200 more than that
    for i, (name, strength, keys) in enumerate([("Home", 80, 0x100), ("Home", 30, 0x100), ("Cafe Rune", 55, 0x100), ("Office", 40, 0x200), ("Free", 20, 0), ("", 90, 0x100)]):
        path = f"{ROOT}/AccessPoint/{i}"
        all_things[path] = Thing(path, **{f"{NM}.AccessPoint": {"Ssid": raw(name), "Strength": dbus.Byte(strength), "Flags": U(bool(keys)), "WpaFlags": U(0), "RsnFlags": U(keys)}})
        spots.append(path)
    card = Card(f"{ROOT}/Devices/2", **{f"{NM}.Device": {"DeviceType": U(2), "Interface": "wlan0", "State": U(30), "Managed": True},
        f"{NM}.Device.Wireless": {"AccessPoints": paths(spots), "ActiveAccessPoint": O("/")}})
    cable = Thing(f"{ROOT}/Devices/1", **{f"{NM}.Device": {"DeviceType": U(1), "Interface": "eth0", "State": U(20), "Managed": True}})
    root = Net(ROOT, **{NM: {"Connectivity": U(4), "WirelessEnabled": True, "ActiveConnections": paths([]), "Devices": paths([cable.path, card.path])}})
    net_name = dbus.service.BusName(NM, BUS)

# ---- Bluetooth
BLUE = "org.bluez"


class Adapter(Thing):
    @dbus.service.method(f"{BLUE}.Adapter1")
    def StartDiscovery(self):
        log("find")
        self.put(f"{BLUE}.Adapter1", Discovering=True)

    @dbus.service.method(f"{BLUE}.Adapter1")
    def StopDiscovery(self):
        log("stop finding")
        self.put(f"{BLUE}.Adapter1", Discovering=False)

    @dbus.service.method(f"{BLUE}.Adapter1", in_signature="o")
    def RemoveDevice(self, path):
        log("remove", path)
        blue.pop(path)
        blue_root.InterfacesRemoved(path, [])


class Device(Thing):
    @dbus.service.method(f"{BLUE}.Device1")
    def Connect(self):
        log("connect", self.sides[f"{BLUE}.Device1"]["Alias"])
        self.put(f"{BLUE}.Device1", Connected=True)

    @dbus.service.method(f"{BLUE}.Device1")
    def Disconnect(self):
        log("disconnect", self.sides[f"{BLUE}.Device1"]["Alias"])
        self.put(f"{BLUE}.Device1", Connected=False)

    @dbus.service.method(f"{BLUE}.Device1", async_callbacks=("done", "failed"))
    def Pair(self, done, failed):
        def yes():
            log("paired")
            self.put(f"{BLUE}.Device1", Paired=True)
            done()

        def no(err):
            log("not paired")
            failed(dbus.DBusException("It was rejected", name=f"{BLUE}.Error.AuthenticationRejected"))

        agent = dbus.Interface(BUS.get_object(*agents[-1], introspect=False), f"{BLUE}.Agent1")
        agent.RequestConfirmation(O(self.path), U(4711), reply_handler=yes, error_handler=no, timeout=60, signature="ou")


class BlueRoot(dbus.service.Object):
    @dbus.service.method("org.freedesktop.DBus.ObjectManager", out_signature="a{oa{sa{sv}}}")
    def GetManagedObjects(self):
        return {O(p): {k: dbus.Dictionary(v, signature="sv") for k, v in t.sides.items()} for p, t in blue.items()}

    @dbus.service.signal("org.freedesktop.DBus.ObjectManager", signature="oas")
    def InterfacesRemoved(self, path, sides):
        pass


class Agents(dbus.service.Object):
    @dbus.service.method(f"{BLUE}.AgentManager1", in_signature="os", sender_keyword="sender")
    def RegisterAgent(self, path, can, sender):
        agents.append((sender, path))


if "blue" in WHICH:
    agents, hci = [], "/org/bluez/hci0"
    device = lambda n, name, kind, paired: Device(f"{hci}/dev_{n}", **{f"{BLUE}.Device1": {
        "Name": name, "Alias": name, "Icon": kind, "Paired": paired, "Connected": False, "Trusted": paired, "Adapter": O(hci)},
        **({f"{BLUE}.Battery1": {"Percentage": dbus.Byte(80)}} if paired else {})})
    blue = {hci: Adapter(hci, **{f"{BLUE}.Adapter1": {"Powered": False, "Discovering": False}})}
    blue |= {d.path: d for d in [device(1, "Headset", "audio-headset", True), device(2, "Keyboard", "input-keyboard", False)]}
    blue_root, blue_agents = BlueRoot(BUS, "/"), Agents(BUS, "/org/bluez")
    blue_name = dbus.service.BusName(BLUE, BUS)

# ---- a player
MPRIS = "org.mpris.MediaPlayer2"


class Player(Thing):
    @dbus.service.method(f"{MPRIS}.Player")
    def PlayPause(self):
        log("playpause")
        now = self.sides[f"{MPRIS}.Player"]["PlaybackStatus"]
        self.put(f"{MPRIS}.Player", PlaybackStatus="Paused" if now == "Playing" else "Playing")

    @dbus.service.method(f"{MPRIS}.Player")
    def Next(self):
        log("next")
        self.put(f"{MPRIS}.Player", Metadata=song("Second song", "Another"))


song = lambda title, *artists: dbus.Dictionary({"xesam:title": title, "xesam:artist": dbus.Array(artists, signature="s")}, signature="sv")
if "player" in WHICH:
    player = Player("/org/mpris/MediaPlayer2", **{MPRIS: {"Identity": "Fake player"}, f"{MPRIS}.Player": {"PlaybackStatus": "Playing", "Metadata": song(os.environ.get("FAKE_SONG", "First song"), "Somebody")}})
    player_name = dbus.service.BusName(f"{MPRIS}.fake", BUS)

# ---- an input method
FCITX = "org.fcitx.Fcitx.Controller1"
# id, name, a few letters, language
METHODS = [("keyboard-us", "Keyboard - English", "en", "en"), ("unikey", "Unikey", "", "vi"), ("pinyin", "Pinyin", "拼", "zh_CN"), ("wubi", "Wubi", "五笔", "zh_CN")]


class Fcitx(dbus.service.Object):
    now, used = 0, False

    @dbus.service.method(FCITX, out_signature="s")
    def CurrentInputMethod(self):
        # it says nothing as long as nobody has typed anything
        return METHODS[self.now][0] if self.used else ""

    @dbus.service.method(FCITX, out_signature="s")
    def CurrentInputMethodGroup(self):
        return "Default"

    @dbus.service.method(FCITX, in_signature="s", out_signature="sssa{sv}a(sssssssbsa{sv})")
    def FullInputMethodGroupInfo(self, name):
        more = dbus.Dictionary({}, signature="sv")
        return name, "unikey", "us", more, [(id, name, name, "", label, language, "", True, "", more) for id, name, label, language in METHODS]

    @dbus.service.method(FCITX, in_signature="s")
    def SetCurrentIM(self, id):
        log("use", id)
        self.used = True
        self.now = [m[0] for m in METHODS].index(id)

    @dbus.service.method(FCITX)
    def Toggle(self):
        log("toggle")
        self.now = 0 if self.now else 1


if "ime" in WHICH:
    fcitx = Fcitx(BUS, "/controller")
    fcitx_name = dbus.service.BusName("org.fcitx.Fcitx5", BUS)

# ---- programs with an icon
SNI, MENU = "org.kde.StatusNotifierItem", "com.canonical.dbusmenu"


class Icon(Thing):
    @dbus.service.method(SNI, in_signature="ii")
    def Activate(self, x, y):
        log("clicked", self.path, "at", x, y)

    @dbus.service.method(SNI, in_signature="ii")
    def SecondaryActivate(self, x, y):
        log("second", self.path)

    @dbus.service.method(SNI, in_signature="is")
    def Scroll(self, by, way):
        log("scrolled", by, way)

    @dbus.service.signal(SNI)
    def NewIcon(self):
        pass


class OnlyMenu(Thing):
    """what libayatana makes: no Activate at all"""


class Menu(dbus.service.Object):
    checked = 0

    @dbus.service.method(MENU, in_signature="i", out_signature="b")
    def AboutToShow(self, id):
        return False

    @dbus.service.method(MENU, in_signature="iias", out_signature="u(ia{sv}av)")
    def GetLayout(self, id, depth, names):
        item = lambda id, **about: dbus.Struct((id, dbus.Dictionary({k.replace("_", "-"): v for k, v in about.items()}, signature="sv"), dbus.Array([], signature="v")), variant_level=1)
        items = {0: [item(1, label="_Open the window"), item(2, type="separator"), item(3, label="Sync", toggle_type="checkmark", toggle_state=self.checked),
                     item(4, label="Can't", enabled=False), item(5, label="Secret", visible=False), item(6, label="More", children_display="submenu"), item(9, label="Quit")],
                 6: [item(7, label="Deep down")]}[id]
        return 1, (id, dbus.Dictionary({}, signature="sv"), dbus.Array(items, signature="v"))

    @dbus.service.method(MENU, in_signature="isvu")
    def Event(self, id, what, data, time):
        log("menu", id, what)
        if id == 3:
            self.checked = 1 - self.checked
            self.LayoutUpdated(2, 0)

    @dbus.service.signal(MENU, signature="ui")
    def LayoutUpdated(self, revision, parent):
        pass


if "logind" in WHICH:
    LOGIND, SEAT = "org.freedesktop.login1", "/org/freedesktop/login1/session/_31"

    class Logind(dbus.service.Object):
        @dbus.service.method(LOGIND + ".Manager", in_signature="u", out_signature="o")
        def GetSessionByPID(self, pid):
            return O(SEAT)

        @dbus.service.method(LOGIND + ".Manager", in_signature="ssss", out_signature="h")
        def Inhibit(self, what, who, why, mode):
            import os
            ours, theirs = os.pipe()
            log("hold", what, mode)
            # it hears when the other end is let go
            GLib.io_add_watch(ours, GLib.IO_HUP, lambda *_: (log("let go"), False)[1])
            out = dbus.types.UnixFd(theirs)
            os.close(theirs)
            return out

        @dbus.service.signal(LOGIND + ".Manager", signature="b")
        def PrepareForSleep(self, before):
            pass

        @dbus.service.method("test.Say", in_signature="s")
        def Say(self, what):
            {"sleep": lambda: self.PrepareForSleep(True), "awake": lambda: self.PrepareForSleep(False), "lock": seat.Lock, "unlock": seat.Unlock}[str(what)]()

    class Seat(dbus.service.Object):
        @dbus.service.method(LOGIND + ".Session", in_signature="b")
        def SetLockedHint(self, on):
            log("locked", bool(on))

        @dbus.service.signal(LOGIND + ".Session", signature="")
        def Lock(self):
            pass

        @dbus.service.signal(LOGIND + ".Session", signature="")
        def Unlock(self):
            pass

    logind_name = dbus.service.BusName(LOGIND, BUS)
    logind, seat = Logind(BUS, "/org/freedesktop/login1"), Seat(BUS, SEAT)

if "power" in WHICH:
    NAME = "org.freedesktop.UPower.PowerProfiles"
    power_name = dbus.service.BusName(NAME, BUS)
    modes = dbus.Array([dbus.Dictionary({"Profile": p, "Driver": "fake"}, signature="sv") for p in ("power-saver", "balanced", "performance")], signature="a{sv}")
    power = Thing("/org/freedesktop/UPower/PowerProfiles", **{NAME.replace(".", "_"): {"ActiveProfile": "balanced", "Profiles": modes}})

if "accounts" in WHICH:
    class Accounts(dbus.service.Object):
        @dbus.service.method("org.freedesktop.Accounts", in_signature="x", out_signature="o")
        def FindUserById(self, uid):
            return O("/org/freedesktop/Accounts/User1")

    class Person(Thing):
        @dbus.service.method("org.freedesktop.Accounts.User", in_signature="s")
        def SetRealName(self, name):
            log("name", name)
            self.sides["org.freedesktop.Accounts.User"]["RealName"] = name

        @dbus.service.method("org.freedesktop.Accounts.User", in_signature="s")
        def SetIconFile(self, file):
            log("picture", file)

    accounts_name = dbus.service.BusName("org.freedesktop.Accounts", BUS)
    accounts = Accounts(BUS, "/org/freedesktop/Accounts")
    person = Person("/org/freedesktop/Accounts/User1", org_freedesktop_Accounts_User={"RealName": "Tess Ter"})

if "tray" in WHICH:
    size = 32
    # red on the left, green on the right
    dots = dbus.ByteArray(b"".join(b"\xff\xe0\x20\x20" if x < size // 2 else b"\xff\x20\xc0\x20" for y in range(size) for x in range(size)))
    picture = dbus.Array([dbus.Struct((size, size, dots), signature="iiay")], signature="(iiay)")
    menu = Menu(BUS, "/Menu")
    about = lambda **more: {SNI: {"Id": "fake", "Title": "Fake program", "Status": "Active", "Menu": O("/Menu"), **more}}
    icons = [Icon("/StatusNotifierItem", **about(IconPixmap=picture)), OnlyMenu("/ayatana", **about(Title="Zed", IconName="no-such-icon"))]
    if "ime" in WHICH:
        # Fcitx puts an icon of its own there
        icons.append(Icon("/fcitx", **about(Id="Fcitx", Title="Input Method", IconPixmap=picture)))

    def register(owner):
        if owner:
            watcher = BUS.get_object("org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher", introspect=False)
            for service in [BUS.get_unique_name(), "/ayatana", "/fcitx"][:len(icons)]:
                watcher.RegisterStatusNotifierItem(service, dbus_interface="org.kde.StatusNotifierWatcher", signature="s", ignore_reply=True)

    BUS.watch_name_owner("org.kde.StatusNotifierWatcher", register)

if "polkit" in WHICH or "polkit-taken" in WHICH:
    KIT, AGENT = "org.freedesktop.PolicyKit1", "org.freedesktop.PolicyKit1.AuthenticationAgent"

    class Refused(dbus.DBusException):
        _dbus_error_name = KIT + ".Error.Failed"

    class Authority(dbus.service.Object):
        agent = None

        @dbus.service.method(KIT + ".Authority", in_signature="(sa{sv})ss", sender_keyword="who")
        def RegisterAuthenticationAgent(self, subject, language, path, who):
            if "polkit-taken" in WHICH:
                raise Refused("An authentication agent already exists for the given subject")
            log("agent", subject[0], subject[1]["session-id"], language, path)
            self.agent = BUS.get_object(who, path, introspect=False)

        @dbus.service.method("test.Say", in_signature="ssa{ss}au")
        def Ask(self, message, cookie, details, who):
            people = dbus.Array([("unix-user", dbus.Dictionary({"uid": U(uid)}, signature="sv")) for uid in who], signature="(sa{sv})")
            self.agent.BeginAuthentication("org.test.do", message, "", dbus.Dictionary(details, signature="ss"), cookie, people, dbus_interface=AGENT, signature="sssa{ss}sa(sa{sv})",
                                           reply_handler=lambda: log("yes", cookie), error_handler=lambda e: log("no", cookie, e.get_dbus_name()), timeout=3600)

        @dbus.service.method("test.Say", in_signature="s")
        def Cancel(self, cookie):
            self.agent.CancelAuthentication(cookie, dbus_interface=AGENT)

    kit_name = dbus.service.BusName(KIT, BUS)
    kit = Authority(BUS, "/org/freedesktop/PolicyKit1/Authority")

log("ready")
GLib.MainLoop().run()
