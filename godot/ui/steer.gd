class_name Steer
extends RefCounted
## One controller's D-pad and left stick in a menu. They give one direction at a time, and held they repeat like a held
## key, which the engine does for keys alone.

const PAD := {
	JOY_BUTTON_DPAD_UP: Vector2.UP, JOY_BUTTON_DPAD_DOWN: Vector2.DOWN,
	JOY_BUTTON_DPAD_LEFT: Vector2.LEFT, JOY_BUTTON_DPAD_RIGHT: Vector2.RIGHT,
}
const DELAY := 0.35
const EVERY := 0.06
## The stick counts from here out, and goes on counting until it is nearly back.
const ENGAGE := 0.5
const RELEASE := 0.3
## It has to be this much further over to the side to turn the corner.
const TURN := 1.3
## Let go, a stick springs back past the middle. The other way counts if it is still held after that.
const SPRING := 0.09

## Whether the direction that `poll` gave is one that is being held.
var again := false

var _device := 0
var _way := Vector2.ZERO
var _at := 0.0
var _ours := false
var _pressed: Array[Vector2] = []
var _last := Vector2.ZERO
var _last_at := 0.0


func _init(device: int) -> void:
	_device = device


## The direction to go in now, or `Vector2.ZERO`. `open` is whether there is a menu to steer in. What was pressed without
## one, for a piece, does nothing in a menu that opens under it.
func poll(now: float, open: bool) -> Vector2:
	var way := _pad_way()
	if way == Vector2.ZERO:
		way = _stick_way(now)
	if way != _way:
		if _way != Vector2.ZERO:
			_last = _way
			_last_at = now
		_way = way
		_at = now + DELAY
		_ours = open
		again = false
		return way if open else Vector2.ZERO
	_ours = _ours and open
	if way == Vector2.ZERO or not _ours or now < _at:
		return Vector2.ZERO
	_at = now + EVERY
	again = true
	return way


## Of two that are held, the one that was pressed last.
func _pad_way() -> Vector2:
	var held: Array[Vector2] = []
	var fresh := Vector2.ZERO
	for b: int in PAD:
		if Input.is_joy_button_pressed(_device, b as JoyButton):
			var way: Vector2 = PAD[b]
			held.append(way)
			if not way in _pressed:
				fresh = way
	_pressed = held
	if fresh != Vector2.ZERO:
		return fresh
	if _way in held:
		return _way
	return held[0] if not held.is_empty() else Vector2.ZERO


func _stick_way(now: float) -> Vector2:
	var v := Vector2(Input.get_joy_axis(_device, JOY_AXIS_LEFT_X), Input.get_joy_axis(_device, JOY_AXIS_LEFT_Y))
	if _way != Vector2.ZERO:
		var on := v.dot(_way)
		var aside := absf(v.x if _way.x == 0.0 else v.y)
		if on > RELEASE and not (aside >= ENGAGE and aside > on * TURN):
			return _way
	if maxf(absf(v.x), absf(v.y)) < ENGAGE:
		return Vector2.ZERO
	var way := Vector2(signf(v.x), 0.0) if absf(v.x) > absf(v.y) else Vector2(0.0, signf(v.y))
	var last := _way
	if last == Vector2.ZERO and now - _last_at < SPRING:
		last = _last
	return Vector2.ZERO if last != Vector2.ZERO and way == -last else way
