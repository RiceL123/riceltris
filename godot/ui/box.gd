class_name Box
extends PanelContainer

var title := ""
var body := VBoxContainer.new()


func _init(box_title: String) -> void:
	title = box_title
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var s := Style.box(Style.PAPER_3, Style.HAIR, 1)
	s.content_margin_left = 14
	s.content_margin_right = 14
	s.content_margin_top = 26
	s.content_margin_bottom = 14
	add_theme_stylebox_override("panel", s)
	body.add_theme_constant_override("separation", 0)
	add_child(body)


func _draw() -> void:
	Style.corners(self, Rect2(Vector2.ZERO, size), Style.INK)
	Style.tag(self, -1, 11, title.to_upper(), 13, Style.INK, Style.ON_INK, false, Style.YELLOW)
