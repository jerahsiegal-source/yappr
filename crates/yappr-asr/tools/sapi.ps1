param([string]$Out)
Add-Type -AssemblyName System.Speech
$fmt = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(16000, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono)
$lines = Get-Content -Encoding UTF8 (Join-Path $Out "lines.txt")
$i = 0
foreach ($l in $lines) {
  $parts = $l.Split("|", 2)
  $s = New-Object System.Speech.Synthesis.SpeechSynthesizer
  $s.SelectVoice($parts[0])
  $s.Rate = 0
  $s.SetOutputToWaveFile((Join-Path $Out ("part{0:D2}.wav" -f $i)), $fmt)
  $s.Speak($parts[1])
  $s.Dispose()
  $i++
}
