class_name Box
extends PanelContainer

var title := ""
var dark := false
var body := VBoxContainer.new()


func _init(box_title := "", is_dark := false, compact := false) -> void:
	title = box_title
	dark = is_dark
	size_flags_horizontal = Control.SIZE_EXPAND_FILL
	var s := Style.box(Style.INK_2 if dark else Style.PAPER_3, Style.INK_3 if dark else Style.HAIR, 1)
	s.content_margin_left = 14 if compact else 22
	s.content_margin_right = s.content_margin_left
	s.content_margin_top = 26 if compact else 30
	s.content_margin_bottom = 14 if compact else 20
	if title == "":
		s.content_margin_top = s.content_margin_bottom
	add_theme_stylebox_override("panel", s)
	body.add_theme_constant_override("separation", 0)
	add_child(body)


func _draw() -> void:
	var r := Rect2(Vector2.ZERO, size)
	Style.corners(self, r, Style.YELLOW if dark else Style.INK)
	if title != "":
		var bg := Style.YELLOW if dark else Style.INK
		var fg := Style.INK if dark else Style.ON_INK
		Style.tag(self, -1, 11, title.to_upper(), 13, bg, fg, false, Style.INK if dark else Style.YELLOW)
