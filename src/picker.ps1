$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
[Windows.Forms.Application]::EnableVisualStyles()
$form = New-Object Windows.Forms.Form
$form.Text = 'Minecraft'
$form.StartPosition = 'CenterScreen'
$form.FormBorderStyle = 'FixedDialog'
$form.MaximizeBox = $false
$form.MinimizeBox = $false
$form.Font = New-Object Drawing.Font('Segoe UI', 10)
$form.ClientSize = New-Object Drawing.Size(460,334)
$label = New-Object Windows.Forms.Label
$label.SetBounds(18,14,428,30)
$label.Text = 'Choose a Minecraft instance'
$list = New-Object Windows.Forms.ListBox
$list.SetBounds(20,50,420,220)
$list.HorizontalScrollbar = $true
$play = New-Object Windows.Forms.Button
$play.SetBounds(232,282,100,34)
$play.Text = 'Play'
$play.DialogResult = 'OK'
$cancel = New-Object Windows.Forms.Button
$cancel.SetBounds(340,282,100,34)
$cancel.Text = 'Cancel'
$cancel.DialogResult = 'Cancel'
$folder = New-Object Windows.Forms.Button
$folder.SetBounds(20,282,144,34)
$folder.Text = 'Open folder'
$folder.DialogResult = 'Retry'
if ($env:HMCL_STEAM_CHOICES) {
    $list.Items.AddRange([object[]]($env:HMCL_STEAM_CHOICES.Split([char]10)))
    $list.SelectedIndex = 0
    $list.Add_DoubleClick({ if ($list.SelectedIndex -ge 0) { $form.DialogResult = 'OK' } })
} else {
    $play.Enabled = $false
    $label.Text = 'Export an HMCL .bat file to the instances folder first.'
}
$form.Controls.AddRange(@($list,$label,$play,$cancel,$folder))
if ($env:HMCL_STEAM_PICKER -eq 'accounts') {
    $form.Text = 'HMCL Steam Bridge'
    $label.Text = 'Choose a Steam account for the Minecraft shortcut'
    $list.SelectedIndex = [int]$env:HMCL_STEAM_SELECTED
    $play.Text = 'Select'
    $folder.Visible = $false
}
$form.AcceptButton = $play
$form.CancelButton = $cancel
switch ($form.ShowDialog()) {
    'OK' { [Console]::Write($list.SelectedIndex) }
    'Retry' { [Console]::Write('folder') }
}
$form.Dispose()
