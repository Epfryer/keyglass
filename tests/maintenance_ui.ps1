param([long]$Window)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -AssemblyName System.Windows.Forms
$root=[System.Windows.Automation.AutomationElement]::FromHandle([IntPtr]$Window)
function Find-Control([string]$name,[System.Windows.Automation.ControlType]$type=$null) {
  for($i=0;$i -lt 30;$i++) {
    $condition=New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty,$name)
    if($null -ne $type){
      $kind=[System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ControlTypeProperty,$type)
      $condition=[System.Windows.Automation.AndCondition]::new($condition,$kind)
    }
    $el=$root.FindFirst([System.Windows.Automation.TreeScope]::Descendants,$condition)
    if($null -ne $el){return $el}
    Start-Sleep -Milliseconds 100
  }
  $all=$root.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition)
  $all | ForEach-Object {$_.Current.Name} | Out-File "$env:KG_OUT\maintenance-uia-names.txt"
  throw "No accessible control named: $name"
}
function Invoke-Control([string]$name) {
  $el=Find-Control $name ([System.Windows.Automation.ControlType]::Button)
  $pattern=$null
  if($el.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern,[ref]$pattern)){$pattern.Invoke()}
  else {
    Write-Output "UIA button has no InvokePattern; keyboard activating: $name"
    $el.SetFocus();[System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
  }
  Start-Sleep -Milliseconds 700
}
function Check([string]$label,[bool]$ok) {
  if(-not $ok){throw "FAIL $label"}
  Write-Output "PASS $label"
}
Invoke-Control 'Help and settings'
$null=Find-Control 'Startup and troubleshooting'
Check 'normal-release help opens maintenance controls' $true
$toggle=Find-Control 'Start KeyGlass when I sign in to Windows' ([System.Windows.Automation.ControlType]::CheckBox)
$p=$toggle.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
Check 'startup is off by default' ($p.Current.ToggleState -eq [System.Windows.Automation.ToggleState]::Off)
$p.Toggle();Start-Sleep -Milliseconds 800
$run=Get-ItemPropertyValue 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' 'KeyGlass'
Check 'startup UI saves the exact executable path to Windows' ($run -eq ('"'+$env:KEYGLASS_EXE+'"'))
$p.Toggle();Start-Sleep -Milliseconds 800
$gone=$null -eq (Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name KeyGlass -ErrorAction SilentlyContinue)
Check 'startup UI removes registration when disabled' $gone
Invoke-Control ('Refresh this app'+[char]0x2019+'s shortcuts')
$null=Find-Control 'Shortcuts refreshed. Open the guide again to see the latest keys.'
Check 'refresh completes through real UI and Rust' $true
Invoke-Control 'Show the welcome card again'
$null=Find-Control 'Welcome to KeyGlass'
Check 'welcome can be reopened through settings' $true
Invoke-Control 'Got it'
Check 'welcome dismissal is saved on disk' ((Get-Content "$env:APPDATA\KeyGlass\settings.json" -Raw | ConvertFrom-Json).first_run_done -eq $true)
Write-Output '7/7 passed'
