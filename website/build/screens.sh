#!/bin/sh
# Copies the blocks into the website, with the imports a project would get from `trueline add`.
set -e
cd "$(dirname "$0")/../.."
for file in adapters/react-tailwind/blocks/*.tsx; do
  sed -e 's#@trueline/cn#@/lib/trueline#; s#@trueline/ui/#@/components/ui/#' "$file" > "website/src/screens/$(basename "$file")"
done
