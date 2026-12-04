#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
codesign --verify --deep --strict dist/PanePilot.app
mkdir -p target/panepilot-package
rm -rf target/panepilot-package/PanePilot.app
cp -R dist/PanePilot.app target/panepilot-package/PanePilot.app
ln -sfn /Applications target/panepilot-package/Applications
hdiutil create -volname PanePilot -srcfolder target/panepilot-package -format UDZO -ov PanePilot-1.0.0.dmg
shasum -a 256 PanePilot-1.0.0.dmg > PanePilot-1.0.0.dmg.sha256
