namespace Programma;

static class Program
{
    [STAThread]
    static void Main()
    {
        ApplicationConfiguration.Initialize();
        Application.Run(new Finestra());
    }
}

public class Finestra : Form
{
    int conta;

    public Finestra()
    {
        Text = "@NOME@";
        ClientSize = new Size(480, 280);
        StartPosition = FormStartPosition.CenterScreen;
        var testo = new Label { Text = "0", Font = new Font("Segoe UI", 32), Dock = DockStyle.Fill, TextAlign = ContentAlignment.MiddleCenter };
        var bottone = new Button { Text = "Conta", Dock = DockStyle.Bottom, Height = 56 };
        bottone.Click += (_, _) => testo.Text = (++conta).ToString();
        Controls.Add(testo);
        Controls.Add(bottone);
    }
}
