"""@NOME@: crea un livello in Unreal Editor. Si esegue dentro Unreal, non con Python normale."""
import unreal

LIVELLO = "/Game/Principale"
livelli = unreal.get_editor_subsystem(unreal.LevelEditorSubsystem)
attori = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)

if unreal.EditorAssetLibrary.does_asset_exist(LIVELLO):
    livelli.load_level(LIVELLO)
else:
    livelli.new_level(LIVELLO)

cubo = unreal.EditorAssetLibrary.load_asset("/Engine/BasicShapes/Cube")
for i in range(5):
    a = attori.spawn_actor_from_object(cubo, unreal.Vector(i * 150.0, 0.0, 50.0))
    a.set_actor_label("Cubo_%d" % i)
attori.spawn_actor_from_class(unreal.DirectionalLight, unreal.Vector(0, 0, 500), unreal.Rotator(-45, 0, 0))
attori.spawn_actor_from_class(unreal.SkyLight, unreal.Vector(0, 0, 300))
attori.spawn_actor_from_class(unreal.PlayerStart, unreal.Vector(-300, 0, 100))
livelli.save_current_level()
unreal.log("Livello creato: " + LIVELLO)
