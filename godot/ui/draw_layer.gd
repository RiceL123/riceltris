class_name DrawLayer
extends Node2D
## One part of a picture with its own draw list. `put` says what it shows as a painter and its arguments, and the
## painter only runs again when those change, so it must not read anything else that can.

var _painter := Callable()
var _args: Array = []
var _wanted := false


static func under(parent: Node) -> DrawLayer:
	var l := DrawLayer.new()
	parent.add_child(l)
	return l


func put(painter: Callable, args: Array) -> void:
	_wanted = true
	if painter == _painter and args == _args:
		return
	_painter = painter
	_args = args
	queue_redraw()


## Hides the layer if it was not put since the last call. Showing a node again redraws it, so layers are only
## hidden here, once it is known which ones the picture uses.
func settle() -> void:
	visible = _wanted
	_wanted = false


func _draw() -> void:
	if _painter.is_valid():
		_painter.callv([self] + _args)
