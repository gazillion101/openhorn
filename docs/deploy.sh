#!/bin/sh
# Build the WebAssembly engine and upload the demo to openhorn.pixtorium.com (a private S3 bucket behind CloudFront).
# Needs the AWS CLI signed in to the account that owns the bucket. usage: docs/deploy.sh [distribution-id]
set -e
cd "$(dirname "$0")/../rt"
cargo build --release --lib --features single --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/*_rt.wasm ../docs/openhorn.wasm
cd ../docs
aws s3 sync . s3://openhorn-pixtorium/ --delete --exclude ".*" --exclude "deploy.sh" --cache-control "public, max-age=300"
aws s3 cp openhorn.wasm s3://openhorn-pixtorium/openhorn.wasm --content-type application/wasm --cache-control "public, max-age=300"
[ -n "$1" ] && aws cloudfront create-invalidation --distribution-id "$1" --paths "/*" --query Invalidation.Status --output text
