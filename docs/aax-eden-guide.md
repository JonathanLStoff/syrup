# AAX Plugins for Pro Tools

SYRUP builds AAX plugins for Pro Tools on Windows (x86-64) and macOS (ARM64 and x86-64). Avid's SDK and PACE's signing tools have their own licenses, so SYRUP never includes them. You download them and tell SYRUP where they are.

## Build Your First AAX Plugin

1. Log in at [avid.com](https://www.avid.com), download the AAX SDK from the AAX Toolkit section of your account (<https://developer.avid.com/aax> has an introduction) and extract it to a short path such as `C:\aax`. Use 2.10 or later. 2.3.2 works too, but its windows cannot follow Pro Tools scaling.
2. Tell your project where it is, then check your computer:

   ```bash
   cargo syrup aax-setup --sdk C:/aax
   cargo syrup aax-doctor
   ```

   `aax-setup` writes `.cargo/config.toml` and adds it to `.gitignore`. `aax-doctor` changes nothing. It lists what is missing and how to fix it.
3. Turn on the format in `Cargo.toml` by adding `aax` to the features of `syrup`.
4. Give the plugin its codes:

   ```rust
   impl Plugin for MyGain {
       const AAX: Option<AaxIds> = Some(AaxIds::new(b"Manu", b"Prod", b"Natv"));
       // ...
   }
   ```

   Each code has four ASCII characters. Avid assigns the first one to your company. Pro Tools sessions find plugins by these codes, so never change them after a release.
5. Build it:

   ```bash
   cargo syrup bundle --format aax
   ```

The result is `target/bundled/<system>/<name>.aaxplugin`. It is not signed.

## Try It

Only **Pro Tools Developer** loads unsigned plugins. All other copies of Pro Tools ignore them.

1. Download Pro Tools Developer from the same Avid account.
2. Email `devauth@avid.com` with the subject "License Request" for the iLok license that it needs.
3. Install the plugin with `cargo syrup bundle --format aax --install`. All users share the plugin folder, so this needs administrator rights. Without them, create a folder called `Plug-Ins` next to the Pro Tools Developer program and copy the bundle there.

Avid's **AAX Validator** checks a plugin without Pro Tools. Get it from the same account. Each check is a program in `AAXValidatorResources/Tools`:

```bash
aaxval.test.describe_validation.exe --bundle_path="C:\path\to\My Gain.aaxplugin"
```

Write the path with backslashes on Windows. With forward slashes the validator says that the plugin cannot be loaded.

## Sign It

Signing makes the plugin load in every copy of Pro Tools. It is not copy protection. PACE also sells that, and SYRUP does not add it.

1. Email `audiosdk@avid.com` with the subject "Pace Tools Request". Give your company name, admin's full name, email, telephone number and iLok username. PACE then tells you how to get the tools.
2. Get a certificate: Authenticode on Windows, or Developer ID Application on macOS.
3. Fill in the settings that `aax-setup` left in `.cargo/config.toml`:

   | Setting | Value |
   | --- | --- |
   | `SYRUP_SIGN_ID` | The certificate: its thumbprint on Windows, its name on macOS |
   | `SYRUP_PACE_WCGUID` | The ID of a wrap config from PACE Central, **or** use the next two |
   | `SYRUP_PACE_CUSTOMER_NUMBER` | Your PACE customer number |
   | `SYRUP_PACE_CUSTOMER_NAME` | Your company name as PACE knows it |

4. Sign in to iLok License Manager and connect the iLok with your signing license. If the license looks expired, synchronize the iLok there.
5. Build and sign:

   ```bash
   cargo syrup bundle --format aax --sign
   ```

SYRUP signs the bundle with `wraptool` and then verifies the signature.

### On a Build Server

Set `SYRUP_PACE_ACCOUNT` and `SYRUP_PACE_PASSWORD` as well. SYRUP then lets `wraptool` use PACE's online signing service, which needs no iLok but must be enabled for your account. Use these two only on build servers: programs on the same computer can see them while `wraptool` runs.

```yaml
# The runner needs the AAX SDK, wraptool and your certificate.
sign-aax:
  runs-on: [self-hosted, windows, aax]
  steps:
    - uses: actions/checkout@v4
    - run: cargo syrup bundle --format aax --sign
      env:
        SYRUP_AAX_SDK_PATH: ${{ vars.SYRUP_AAX_SDK_PATH }}
        SYRUP_SIGN_ID: ${{ secrets.SYRUP_SIGN_ID }}
        SYRUP_PACE_WCGUID: ${{ secrets.SYRUP_PACE_WCGUID }}
        SYRUP_PACE_ACCOUNT: ${{ secrets.SYRUP_PACE_ACCOUNT }}
        SYRUP_PACE_PASSWORD: ${{ secrets.SYRUP_PACE_PASSWORD }}
```

The SDK's license does not let you publish it, so never put it in a public repository or build cache.

## More Pro Tools Features

- **AudioSuite:** add `.audiosuite(b"Asui")` to the codes, and the live processor also appears in the AudioSuite menu.
- **Whole clips:** for effects that need the entire clip, such as normalizing, set `offline` in the descriptor and return an `OfflineAudioProcessor` from `Plugin::offline`. It can analyze the clip first, read any part of it and make the result longer. `render_offline` runs the same code without a host.
- **AudioSuite only:** use `AaxIds::audiosuite_only`.
- **Several channel layouts:** list the extra ones in `other_layouts` in the descriptor, and give each one its own code with `AaxIds::other_layouts`, in the same order. Mono, stereo, surround up to 9.1.6 and Ambisonics work.
- **Gain reduction meters:** set `gain_reduction` in the descriptor and return the amount from `AudioProcessor::gain_reduction`.
- **Control surfaces:** SYRUP lays out knobs in the order of your parameters. To use your own layout, name its file in `Cargo.toml`:

  ```toml
  [package.metadata.syrup]
  aax-page-tables = "PageTables.xml"
  ```

- **Menu category:** `.category(AaxCategory::Dynamics)`.

## Limits

- Layouts that Pro Tools does not have, such as 6.0 Music, are an error.
- Sidechains are mono, which is a limit of Pro Tools. SYRUP copies the sound to every sidechain channel.
- AAX DSP for HDX cards is not supported.

## Before You Release

Avid can certify plugins and lists its requirements on the developer site. At least run every check of the AAX Validator, and open, save and reload a session in Pro Tools.
