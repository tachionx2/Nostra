using UnityEngine;

/// @NOME@: il gioco si costruisce da solo all'avvio, senza scena preparata a mano.
public class Gioco : MonoBehaviour
{
    Transform cubo;

    [RuntimeInitializeOnLoadMethod(RuntimeInitializeLoadType.AfterSceneLoad)]
    static void Avvia() => new GameObject("Gioco").AddComponent<Gioco>();

    void Start()
    {
        if (Camera.main == null)
        {
            var c = new GameObject("Camera") { tag = "MainCamera" }.AddComponent<Camera>();
            c.transform.position = new Vector3(0, 1, -5);
        }
        new GameObject("Luce").AddComponent<Light>().type = LightType.Directional;
        cubo = GameObject.CreatePrimitive(PrimitiveType.Cube).transform;
    }

    void Update() => cubo.Rotate(20 * Time.deltaTime, 45 * Time.deltaTime, 0);
}
