extends Node2D
# @NOME@: tocca lo schermo o usa le frecce per muovere il cerchio.

var pos := Vector2(360, 640)
var meta := Vector2(360, 640)

func _input(e: InputEvent) -> void:
	if e is InputEventScreenTouch or e is InputEventScreenDrag or e is InputEventMouseButton:
		meta = e.position

func _process(delta: float) -> void:
	var d := Input.get_vector("ui_left", "ui_right", "ui_up", "ui_down")
	if d != Vector2.ZERO:
		meta = pos + d * 60.0
	pos = pos.lerp(meta, 1.0 - exp(-8.0 * delta))
	queue_redraw()

func _draw() -> void:
	draw_circle(pos, 48.0, Color(0.36, 0.77, 0.72))
