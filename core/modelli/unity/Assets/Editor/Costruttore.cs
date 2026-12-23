using System;
using System.IO;
using UnityEditor;
using UnityEditor.Build.Reporting;
using UnityEditor.SceneManagement;

/// Chiamato da Nostra: Unity -batchmode -executeMethod Costruttore.Windows (oppure Costruttore.Android)
public static class Costruttore
{
    public static void Windows() => Fai(BuildTarget.StandaloneWindows64, "@FILE@/@FILE@.exe");
    public static void Android() => Fai(BuildTarget.Android, "@FILE@.apk");

    static void Fai(BuildTarget bersaglio, string nome)
    {
        const string scena = "Assets/Principale.unity";
        if (!File.Exists(scena)) EditorSceneManager.SaveScene(EditorSceneManager.NewScene(NewSceneSetup.DefaultGameObjects), scena);
        var uscita = Environment.GetEnvironmentVariable("NOSTRA_USCITA") ?? "uscita";
        PlayerSettings.productName = "@NOME@";
        PlayerSettings.SetApplicationIdentifier(UnityEditor.Build.NamedBuildTarget.Android, "@PAC@");
        var r = BuildPipeline.BuildPlayer(new[] { scena }, Path.Combine(uscita, nome), bersaglio, BuildOptions.None);
        EditorApplication.Exit(r.summary.result == BuildResult.Succeeded ? 0 : 1);
    }
}
