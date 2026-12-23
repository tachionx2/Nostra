# @NOME@
[CmdletBinding()]
param([string]$Nome = "mondo")
$ErrorActionPreference = "Stop"
Write-Output "Ciao $Nome, sono PowerShell $($PSVersionTable.PSVersion)"
