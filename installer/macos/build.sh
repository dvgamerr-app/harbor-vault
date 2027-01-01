#!/bin/bash
# Builds, signs and assembles "Harbor Vault.app" with its AutoFill extension. See docs/macos.md.
set -euo pipefail

if [[ ${1:-} != --app-only ]]; then
    : "${HARBOR_VAULT_TEAM_ID:?Set it to the Apple developer team ID}"
    : "${APP_PROFILE:?Set it to the provisioning profile of the application}"
    : "${EXTENSION_PROFILE:?Set it to the provisioning profile of the extension}"
    identity=${SIGN_IDENTITY:-Apple Development}
fi
# Same as in src/passkey_provider/macos.rs.
bundle=app.dvgamerr.harbor-vault
export MACOSX_DEPLOYMENT_TARGET=14.0

cd "$(dirname "$0")/../.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
target="$(uname -m | sed s/arm64/aarch64/)-apple-darwin"
out=target/macos
app="$out/Harbor Vault.app"
extension="$app/Contents/PlugIns/Harbor Vault AutoFill.appex"

cargo build --locked --release --bin harbor-vault --target "$target"

rm -rf "$out"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "target/$target/release/harbor-vault" "$app/Contents/MacOS/"
sips -s format icns -z 256 256 assets/app/app.ico --out "$app/Contents/Resources/app.icns" >/dev/null

plist() {
    printf '%s\n' '<?xml version="1.0" encoding="UTF-8"?>' \
        '<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">' \
        '<plist version="1.0"><dict>'
    cat
    echo '</dict></plist>'
}

common="<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
<key>LSMinimumSystemVersion</key><string>14.0</string>"

plist >"$app/Contents/Info.plist" <<EOF
<key>CFBundleIdentifier</key><string>$bundle</string>
<key>CFBundleName</key><string>Harbor Vault</string>
<key>CFBundleExecutable</key><string>harbor-vault</string>
<key>CFBundleIconFile</key><string>app</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSHighResolutionCapable</key><true/>
$common
EOF

if [[ ${1:-} == --app-only ]]; then
    codesign --force --sign - "$app"
    codesign --verify --deep --strict "$app"
    exit 0
fi

group=$HARBOR_VAULT_TEAM_ID.$bundle
mkdir -p "$extension/Contents/MacOS"
xcrun swiftc -O -swift-version 5 -module-name HarborVaultAutoFill -application-extension \
    -target "$(uname -m)-apple-macos14.0" -Xlinker -e -Xlinker _NSExtensionMain \
    -o "$extension/Contents/MacOS/autofill" installer/macos/CredentialProviderViewController.swift
cp "$APP_PROFILE" "$app/Contents/embedded.provisionprofile"
cp "$EXTENSION_PROFILE" "$extension/Contents/embedded.provisionprofile"

plist >"$extension/Contents/Info.plist" <<EOF
<key>CFBundleIdentifier</key><string>$bundle.autofill</string>
<key>CFBundleName</key><string>Harbor Vault AutoFill</string>
<key>CFBundleDisplayName</key><string>Harbor Vault</string>
<key>CFBundleExecutable</key><string>autofill</string>
<key>CFBundlePackageType</key><string>XPC!</string>
<key>CFBundleSupportedPlatforms</key><array><string>MacOSX</string></array>
<key>HarborVaultGroup</key><string>$group</string>
<key>NSFaceIDUsageDescription</key><string>Confirms that you want to use a passkey.</string>
<key>NSExtension</key><dict>
<key>NSExtensionPointIdentifier</key><string>com.apple.authentication-services-credential-provider-ui</string>
<key>NSExtensionPrincipalClass</key><string>CredentialProviderViewController</string>
<key>NSExtensionAttributes</key><dict>
<key>ASCredentialProviderExtensionCapabilities</key><dict><key>ProvidesPasskeys</key><true/></dict>
</dict></dict>
$common
EOF

entitlements() {
    plist <<EOF
<key>com.apple.application-identifier</key><string>$HARBOR_VAULT_TEAM_ID.$1</string>
<key>com.apple.developer.team-identifier</key><string>$HARBOR_VAULT_TEAM_ID</string>
<key>com.apple.developer.authentication-services.autofill-credential-provider</key><true/>
<key>com.apple.security.application-groups</key><array><string>$group</string></array>
$2
EOF
}
entitlements "$bundle" "" >"$out/app.entitlements"
entitlements "$bundle.autofill" "<key>com.apple.security.app-sandbox</key><true/>" >"$out/autofill.entitlements"

# The extension first: the signature of the application covers it.
codesign --force --options runtime --timestamp=none --sign "$identity" \
    --entitlements "$out/autofill.entitlements" "$extension"
codesign --force --options runtime --timestamp=none --sign "$identity" \
    --entitlements "$out/app.entitlements" "$app"
codesign --verify --deep --strict "$app"
echo "Built $app"
