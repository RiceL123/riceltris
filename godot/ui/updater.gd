class_name Updater
extends Node
## Keeps the desktop app up to date from the project's releases on GitHub, as the terminal app does
## (crates/riceltris-tui/src/update.rs): on start it asks for the latest release, and when that is newer it is offered
## on the menu. Taken, the platform's archive is downloaded, checked against the release's SHA256SUMS, unpacked over
## the app where it stands, and the app starts again. A file being replaced is first moved aside (a running program and
## its library can be moved, though not always overwritten), and put back if the update can't be finished; what was
## moved aside is removed on the next start. Not in the browser, nor when run from the editor.
##
## Started with --update, it updates without a window, says how that went and quits, as `riceltris --update` does in the
## terminal. RICELTRIS_RELEASE_API asks another address for the latest release, as there.

signal changed

const REPO := "RiceL123/riceltris"
## Moved-aside files end in this, so that only they are removed on the next start.
const ASIDE := ".riceltris-old"
const ARCHIVE := "user://update.zip"

enum State { OFF, CHECKING, LATEST, AVAILABLE, DOWNLOADING, INSTALLED, FAILED }

var state := State.OFF
## The release offered, or being installed: "0.6.9".
var version := ""
## What went wrong, when it failed.
var error := ""
var _asset_url := ""
var _sums_url := ""
var _http: HTTPRequest


## The version running, as the core gives it.
static func current() -> String:
	return str(RiceltrisGame.about().version)


## Whether this copy can update itself: an exported desktop app.
static func supported() -> bool:
	return not OS.has_feature("web") and not OS.has_feature("editor") and asset_name() != ""


## The release's archive for this platform, as the release workflow names it.
static func asset_name() -> String:
	match OS.get_name():
		"Linux":
			return "riceltris-gui-linux-x86_64.zip" if Engine.get_architecture_name() == "x86_64" else ""
		"Windows":
			return "riceltris-gui-windows-x86_64.zip"
		"macOS":
			return "riceltris-gui-macos.zip"
	return ""


static func is_newer(candidate: String, than: String) -> bool:
	var a := _parts(candidate)
	var b := _parts(than)
	for i in 3:
		if a[i] != b[i]:
			return a[i] > b[i]
	return false


static func _parts(v: String) -> Array[int]:
	var core := v.strip_edges().trim_prefix("v").get_slice("-", 0).get_slice("+", 0)
	var out: Array[int] = [0, 0, 0]
	var bits := core.split(".")
	for i in mini(3, bits.size()):
		out[i] = bits[i].to_int()
	return out


## Where the app's files are: the folder of the program, or on macOS the folder the app bundle is in.
static func _root() -> String:
	var exe := OS.get_executable_path().get_base_dir()
	if OS.get_name() == "macOS":
		return exe.path_join("../../..").simplify_path()
	return exe


## The app bundle's own name on macOS ("riceltris.app"), which the archive's may not be if it was renamed.
static func _bundle() -> String:
	return OS.get_executable_path().get_base_dir().path_join("../..").simplify_path().get_file()


func _ready() -> void:
	if not supported():
		return
	# On macOS all through the bundle; elsewhere only beside the program, which may stand in a folder of other things.
	if OS.get_name() == "macOS":
		_clear_aside(_root().path_join(_bundle()), true)
	else:
		_clear_aside(_root(), false)
	_http = HTTPRequest.new()
	_http.use_threads = true
	add_child(_http)
	if _from_command_line():
		print("riceltris %s: checking %s for updates…" % [current(), REPO])
		changed.connect(_say)
	check()


static func _from_command_line() -> bool:
	return "--update" in OS.get_cmdline_args() or "--update" in OS.get_cmdline_user_args()


## For --update: goes on to install what was found, and says how it ended.
func _say() -> void:
	match state:
		State.LATEST:
			print("Already up to date (latest release is %s)." % version)
			get_tree().quit()
		State.AVAILABLE:
			print("Downloading %s (%s)…" % [version, asset_name()])
			act()
		State.INSTALLED:
			print("Updated to %s." % version)
			get_tree().quit()
		State.FAILED:
			printerr("Update failed: " + error)
			get_tree().quit(1)


## Whether there is an update to show on the menu: one to take, on its way, in and waiting for a restart, or one that
## failed to go in (a check that failed, as when offline, is not shown).
func offered() -> bool:
	return state in [State.AVAILABLE, State.DOWNLOADING, State.INSTALLED] or (state == State.FAILED and _asset_url != "")


func busy() -> bool:
	return state in [State.CHECKING, State.DOWNLOADING]


## Asks for the latest release.
func check() -> void:
	if not supported() or busy():
		return
	_to(State.CHECKING)
	_http.request_completed.connect(_on_release, CONNECT_ONE_SHOT)
	var api := OS.get_environment("RICELTRIS_RELEASE_API")
	if api == "":
		api = "https://api.github.com/repos/%s/releases/latest" % REPO
	var err := _http.request(api, _headers())
	if err != OK:
		_http.request_completed.disconnect(_on_release)
		_fail("could not reach GitHub")


## Downloads the release offered and puts it in place, or starts the app again once it is in.
func act() -> void:
	match state:
		State.AVAILABLE:
			_download()
		State.INSTALLED:
			restart()
		State.FAILED, State.LATEST:
			check()


## How far the download has come, 0 to 1, or -1 while that is not known.
func progress() -> float:
	if state != State.DOWNLOADING or _http.get_body_size() <= 0:
		return -1.0
	return float(_http.get_downloaded_bytes()) / _http.get_body_size()


func restart() -> void:
	OS.create_process(OS.get_executable_path(), OS.get_cmdline_args())
	get_tree().quit()


func _headers() -> PackedStringArray:
	return PackedStringArray(["User-Agent: riceltris/" + current(), "Accept: application/vnd.github+json"])


func _to(s: State) -> void:
	state = s
	changed.emit()


func _fail(why: String) -> void:
	error = why
	_to(State.FAILED)


func _on_release(result: int, code: int, _headers_in: PackedStringArray, body: PackedByteArray) -> void:
	if result != HTTPRequest.RESULT_SUCCESS:
		_fail("could not reach GitHub")
		return
	if code == 404:
		_fail("no releases published yet")
		return
	var rel: Variant = JSON.parse_string(body.get_string_from_utf8())
	if code != 200 or not rel is Dictionary:
		_fail("bad reply from GitHub")
		return
	version = str(rel.get("tag_name", "")).trim_prefix("v")
	if not is_newer(version, current()):
		_to(State.LATEST)
		return
	_asset_url = ""
	_sums_url = ""
	for a: Dictionary in rel.get("assets", []):
		if a.get("name") == asset_name():
			_asset_url = str(a.browser_download_url)
		elif a.get("name") == "SHA256SUMS":
			_sums_url = str(a.browser_download_url)
	if _asset_url == "" or _sums_url == "":
		_fail("release %s has no download for this computer yet" % version)
		return
	_to(State.AVAILABLE)


func _download() -> void:
	_to(State.DOWNLOADING)
	_http.request_completed.connect(_on_sums, CONNECT_ONE_SHOT)
	if _http.request(_sums_url, _headers()) != OK:
		_http.request_completed.disconnect(_on_sums)
		_fail("download failed")


func _on_sums(result: int, code: int, _h: PackedStringArray, body: PackedByteArray) -> void:
	if result != HTTPRequest.RESULT_SUCCESS or code != 200:
		_fail("download failed")
		return
	var want := ""
	for line in body.get_string_from_utf8().split("\n"):
		var bits := line.strip_edges().split(" ", false)
		if bits.size() == 2 and bits[1].trim_prefix("*") == asset_name():
			want = bits[0].to_lower()
	if want == "":
		_fail("SHA256SUMS has no entry for " + asset_name())
		return
	_http.download_file = ProjectSettings.globalize_path(ARCHIVE)
	_http.request_completed.connect(func(r: int, c: int, _hh: PackedStringArray, _b: PackedByteArray) -> void:
		_http.download_file = ""
		if r != HTTPRequest.RESULT_SUCCESS or c != 200:
			_fail("download failed")
		else:
			_install(want), CONNECT_ONE_SHOT)
	if _http.request(_asset_url, _headers()) != OK:
		_http.download_file = ""
		_fail("download failed")


func _install(want: String) -> void:
	var path := ProjectSettings.globalize_path(ARCHIVE)
	if _sha256(path) != want:
		DirAccess.remove_absolute(path)
		_fail("the download was damaged; nothing was changed")
		return
	var zip := ZIPReader.new()
	if zip.open(path) != OK:
		_fail("the download can't be opened; nothing was changed")
		return
	var root := _root()
	var mac := OS.get_name() == "macOS"
	var placed: Array[String] = []
	var moved: Array[String] = []
	var why := ""
	for entry in zip.get_files():
		if entry.ends_with("/"):
			continue
		var rel := entry
		# The archive's bundle goes where this one is, under the name it has here.
		if mac:
			var at := rel.find(".app/")
			if at < 0:
				continue
			rel = _bundle().path_join(rel.substr(at + 5))
		var target := root.path_join(rel)
		DirAccess.make_dir_recursive_absolute(target.get_base_dir())
		if FileAccess.file_exists(target):
			DirAccess.remove_absolute(target + ASIDE)
			if DirAccess.rename_absolute(target, target + ASIDE) != OK:
				why = "no permission to change " + root
				break
			moved.append(target)
		var f := FileAccess.open(target, FileAccess.WRITE)
		if f == null:
			why = "no permission to write in " + root
			break
		f.store_buffer(zip.read_file(entry))
		f.close()
		placed.append(target)
		# The archive keeps no permissions: a file replaced keeps those it had, so the program is runnable again, and
		# what is new among a bundle's programs is made runnable.
		if not OS.has_feature("windows"):
			if target in moved:
				FileAccess.set_unix_permissions(target, FileAccess.get_unix_permissions(target + ASIDE))
			elif mac and "/Contents/MacOS/" in target:
				FileAccess.set_unix_permissions(target, 493)  # rwxr-xr-x
	zip.close()
	DirAccess.remove_absolute(path)
	if why != "":
		# Put back what was there: the app is as it was.
		for t in placed:
			if not t in moved:
				DirAccess.remove_absolute(t)
		for t in moved:
			DirAccess.remove_absolute(t)
			DirAccess.rename_absolute(t + ASIDE, t)
		_fail(why)
		return
	_to(State.INSTALLED)


static func _sha256(path: String) -> String:
	var f := FileAccess.open(path, FileAccess.READ)
	if f == null:
		return ""
	var ctx := HashingContext.new()
	ctx.start(HashingContext.HASH_SHA256)
	while not f.eof_reached():
		ctx.update(f.get_buffer(1 << 20))
	return ctx.finish().hex_encode()


## Removes what an update moved aside in `dir`, and in the folders in it when `deep`.
static func _clear_aside(dir: String, deep: bool) -> void:
	var d := DirAccess.open(dir)
	if d == null:
		return
	for name in d.get_files():
		if name.ends_with(ASIDE):
			d.remove(name)
	if deep:
		for sub in d.get_directories():
			_clear_aside(dir.path_join(sub), true)
