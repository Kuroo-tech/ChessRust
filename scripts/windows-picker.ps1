# Invoke controls only in the file dialog belonging to the launched WebView2 tree.
param([int]$Application, [string]$FileName)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient
Add-Type -AssemblyName UIAutomationTypes
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class PickerInput {
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    public static extern IntPtr SendMessage(IntPtr h, uint msg, IntPtr w, string value);
}
"@
$automation = [System.Windows.Automation.AutomationElement]
$scope = [System.Windows.Automation.TreeScope]
$ids = @($Application)
$processes = Get-CimInstance Win32_Process -Filter "name='msedgewebview2.exe'"
for ($i = 0; $i -lt 4; $i++) {
    $ids += @($processes | Where-Object ParentProcessId -In $ids | Select-Object -ExpandProperty ProcessId)
}
$dialogs = [System.Windows.Automation.PropertyCondition]::new($automation::ClassNameProperty, '#32770')
for ($i=0; $i -lt 12; $i++) {
    $windows = $automation::RootElement.FindAll($scope::Children, $dialogs)
    $owned = [System.Windows.Automation.PropertyCondition]::new($automation::ProcessIdProperty, $Application)
    $appWindow = $automation::RootElement.FindFirst($scope::Children, $owned)
    if ($appWindow) {
        $windows = @($windows) + @($appWindow.FindAll($scope::Descendants, $dialogs))
    }
    foreach ($window in $windows) {
        if ($window.Current.ProcessId -notin $ids -or $window.Current.IsOffscreen) {continue}
        $control = if ($FileName) {'1'} else {'2'}
        $controlId = [System.Windows.Automation.PropertyCondition]::new($automation::AutomationIdProperty, $control)
        $class = [System.Windows.Automation.PropertyCondition]::new($automation::ClassNameProperty, 'Button')
        $filter = [System.Windows.Automation.AndCondition]::new($controlId, $class)
        $button = $window.FindFirst($scope::Descendants, $filter)
        if (!$button -or !$button.Current.NativeWindowHandle -or $button.Current.ProcessId -notin $ids) {continue}
        if ($FileName) {
            $editId = [System.Windows.Automation.PropertyCondition]::new($automation::AutomationIdProperty, '1148')
            $edit = $window.FindFirst($scope::Descendants, $editId)
            if (!$edit) {continue}
            $type = [System.Windows.Automation.PropertyCondition]::new($automation::ClassNameProperty, 'Edit')
            $edit = $edit.FindFirst($scope::Subtree, $type)
            if (!$edit) {continue}
            # Some WebView2 builds expose this Win32 Edit as a generic pane without ValuePattern.
            $handle = $edit.Current.NativeWindowHandle
            if (!$handle -or $edit.Current.ProcessId -notin $ids) {throw 'Unowned edit'}
            $path = (Resolve-Path -LiteralPath $FileName).Path
            if ([PickerInput]::SendMessage($handle, 12, 0, $path) -eq [intptr]::Zero) {throw 'WM_SETTEXT failed'}
            Start-Sleep -Milliseconds 400
        }
        if ([PickerInput]::SendMessage($button.Current.NativeWindowHandle, 245, 0, $null) -ne [intptr]::Zero) {throw 'BM_CLICK failed'}
        Start-Sleep -Milliseconds 550
        if ($appWindow.FindFirst($scope::Descendants, $dialogs)) {throw 'File dialog still open'}
        Write-Output "Native common dialog action $control"
        exit 0
    }
    Start-Sleep -Milliseconds 200
}
throw 'Owned common dialog unavailable'
