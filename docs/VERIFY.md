# Check a Waveline download

These results cover the four files on the [v1.6 release page](https://github.com/saakedev/waveline/releases/tag/v1.6). For another version, compare your file with the digest on its own release page.

| v1.6 file | Bytes | SHA-256 vs. GitHub | Microsoft Defender |
| --- | ---: | --- | --- |
| [Waveline-Setup.exe](https://github.com/saakedev/waveline/releases/download/v1.6/Waveline-Setup.exe) | 14,444,032 | Match | No threats reported |
| [Waveline.dmg](https://github.com/saakedev/waveline/releases/download/v1.6/Waveline.dmg) | 13,573,837 | Match | No threats reported |
| [Waveline-linux-x86_64.deb](https://github.com/saakedev/waveline/releases/download/v1.6/Waveline-linux-x86_64.deb) | 6,369,320 | Match | No threats reported |
| [Waveline-linux-x86_64.tar.gz](https://github.com/saakedev/waveline/releases/download/v1.6/Waveline-linux-x86_64.tar.gz) | 8,777,138 | Match | No threats reported |

**What this proves.** A matching checksum means your copy matches the published file byte for byte. A scan reports what that scanner detected at that time. Neither verifies the publisher’s identity or guarantees the software is safe.

The Windows file has no Authenticode signature. The Mac app has no Apple Developer ID notarization. The Linux files have no signature of their own. Your operating system may block the download. If you prefer, [try Waveline in a browser](https://wavelineapp.com/) without installing anything.

For the previous downloads, see the [v1.5.1 verification notes](https://github.com/saakedev/waveline/blob/e757339/docs/VERIFY.md).

## Windows

Open PowerShell in the folder containing the installer. These commands only inspect the file.

```powershell
Get-FileHash -LiteralPath .\Waveline-Setup.exe -Algorithm SHA256
(Get-AuthenticodeSignature -LiteralPath .\Waveline-Setup.exe).Status
```

Expected SHA-256 for `Waveline-Setup.exe` in v1.6

```text
971f7a6ab5e6c9011d45508d58e603beeab4e28dca186b212d27e285d0acef8b
```

Expected signature status for v1.6 is `NotSigned`. You can also compare with the [published checksum file](https://github.com/saakedev/waveline/releases/download/v1.6/Waveline-Setup.exe.sha256).

## Mac

In Terminal, go to the folder containing the disk image and run

```sh
shasum -a 256 Waveline.dmg
```

Expected SHA-256 for `Waveline.dmg` in v1.6

```text
22a65c898e7ea991a6f637a54a0eec84f03c14602459ce266317772674dd1eb6
```

## Linux

In a terminal, go to the folder containing your download and run the line for it

```sh
sha256sum Waveline-linux-x86_64.deb
sha256sum Waveline-linux-x86_64.tar.gz
```

Expected SHA-256 for `Waveline-linux-x86_64.deb` in v1.6

```text
60beb92c68f7a3c0522f2da3852e2a019384f9b316c78c0a94d7bad7381acea5
```

Expected SHA-256 for `Waveline-linux-x86_64.tar.gz` in v1.6

```text
dcc31c16f74ed4ae10dfe0bc163b9e5c5edbe3f577d95d56fe72eaabf5426080
```

## If the numbers differ

Compare all 64 characters, ignoring letter case. **If the numbers differ, stop before opening the file.** Check the release version, download a fresh copy from GitHub and [report a persistent mismatch privately](../SECURITY.md#report-a-security-issue).

## How the checks ran

The maintainer downloaded all four v1.6 files from GitHub and compared each size and SHA-256 with [GitHub’s release metadata](https://api.github.com/repos/saakedev/waveline/releases/tags/v1.6). They also match `SHA256SUMS` and the Windows checksum file on the release page. All four had the same hashes before and after the scan.

- **Time** · 27 December 2026, 20:35 UTC
- **Scanner** · Microsoft Defender Antivirus 4.18.26110.10, engine 1.1.26110.10, security intelligence 1.467.203.0
- **Scope** · Four individual custom file scans on Windows. Each returned exit code 0 and explicitly reported no threats. The Mac and Linux downloads were scanned as files. Nothing was mounted, unpacked by hand or executed for this check.
- **Limits** · This was a maintainer-run scan with one engine. There is no independent code audit or multi-engine score attached to these results.

<details>
<summary>Repeat the scan on Windows</summary>

With Microsoft Defender enabled, run the following in PowerShell from the folder containing the downloads. The installed version and results may change.

```powershell
Get-MpComputerStatus | Select-Object AMEngineVersion, AntivirusSignatureVersion
$scanner = Join-Path $env:ProgramData 'Microsoft\Windows Defender\Platform\CurrentVersion\MpCmdRun.exe'
foreach ($name in 'Waveline-Setup.exe', 'Waveline.dmg', 'Waveline-linux-x86_64.deb', 'Waveline-linux-x86_64.tar.gz') {
    $file = (Resolve-Path -LiteralPath $name -ErrorAction Stop).Path
    & $scanner -Scan -ScanType 3 -File $file -DisableRemediation -CpuThrottling
    if ($LASTEXITCODE -ne 0) { throw "Check the scan result for $name" }
}
```

Read the result for each file. [Microsoft’s command reference](https://learn.microsoft.com/en-us/defender-endpoint/command-line-arguments-microsoft-defender-antivirus) explains custom scans and scanner locations.

</details>

## Follow the build

[Source at v1.6](https://github.com/saakedev/waveline/tree/37316f007769d0e8803764bc9d6fdad86a6c0080) · [CI run](https://github.com/saakedev/waveline/actions/runs/52105156692) · [Release build](https://github.com/saakedev/waveline/actions/runs/52105162801) · [Release workflow](../.github/workflows/release.yml)

[Back to Waveline](../README.md) · [Privacy and security](../SECURITY.md)
