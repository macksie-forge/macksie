#!/usr/bin/env bash
# vm-install-test.sh — Disposable VM test for the Macksie node package.
#
# Boots a clean Debian 12 VM, installs the node package, verifies the
# unclaimed health check, then destroys everything. Proves the exact same
# package installs on a clean Linux machine.
#
# Requires: virt-install, mkisofs, qemu-img, virsh, ssh, scp
# Must be run as a user in the libvirt group.

set -euo pipefail

VM_NAME="macksie-install-test"
BASE_IMAGE="/home/maxwell/vms/images/debian-12-generic-amd64.qcow2"
OVERLAY_IMAGE="/tmp/${VM_NAME}.qcow2"
CLOUDINIT_DIR="/tmp/${VM_NAME}-cloudinit"
CLOUDINIT_ISO="/tmp/${VM_NAME}-seed.iso"
SSH_KEY=$(cat ~/.ssh/id_ed25519.pub)
PACKAGE_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BINARY_PATH="${PACKAGE_DIR}/../../core/target/release/macksie-core"

cleanup() {
    echo ""
    echo "=== Cleaning up ==="
    virsh -c qemu:///system destroy "$VM_NAME" 2>/dev/null || true
    virsh -c qemu:///system undefine "$VM_NAME" --remove-all-storage 2>/dev/null || true
    rm -f "$OVERLAY_IMAGE" "$CLOUDINIT_ISO"
    rm -rf "$CLOUDINIT_DIR"
    echo "Cleanup complete. Original template untouched."
}

trap cleanup EXIT

echo "=== Macksie Node Package — Disposable VM Test ==="
echo ""

# Verify prerequisites
for tool in virt-install mkisofs qemu-img virsh ssh scp; do
    if ! which "$tool" &>/dev/null; then
        echo "ERROR: $tool not found"
        exit 1
    fi
done

if [[ ! -f "$BASE_IMAGE" ]]; then
    echo "ERROR: Base image not found: $BASE_IMAGE"
    exit 1
fi

if [[ ! -f "$BINARY_PATH" ]]; then
    echo "ERROR: Binary not found: $BINARY_PATH"
    echo "Run 'cargo build --release' in core/ first."
    exit 1
fi

# Check no existing VM with this name
if virsh -c qemu:///system dominfo "$VM_NAME" &>/dev/null; then
    echo "ERROR: VM $VM_NAME already exists. Destroy it first."
    exit 1
fi

# 1. Create overlay disk
echo "[1/7] Creating overlay disk"
qemu-img create -f qcow2 -F qcow2 -b "$BASE_IMAGE" "$OVERLAY_IMAGE" 10G

# 2. Create cloud-init seed ISO
echo "[2/7] Creating cloud-init seed"
mkdir -p "$CLOUDINIT_DIR"

cat > "$CLOUDINIT_DIR/meta-data" <<META
instance-id: ${VM_NAME}
local-hostname: ${VM_NAME}
META

cat > "$CLOUDINIT_DIR/user-data" <<USERDATA
#cloud-config
users:
  - name: testuser
    sudo: ALL=(ALL) NOPASSWD:ALL
    shell: /bin/bash
    ssh_authorized_keys:
      - ${SSH_KEY}
ssh_pwauth: false
timezone: America/New_York
packages:
  - curl
  - python3
USERDATA

mkisofs -output "$CLOUDINIT_ISO" -volid cidata \
    -joliet -rock "$CLOUDINIT_DIR/meta-data" "$CLOUDINIT_DIR/user-data" 2>/dev/null

# 3. Boot the VM
echo "[3/7] Booting test VM (this takes ~30 seconds)"
virt-install \
    --connect qemu:///system \
    --name "$VM_NAME" \
    --memory 1536 \
    --vcpus 1 \
    --import \
    --disk "path=$OVERLAY_IMAGE,format=qcow2,bus=virtio" \
    --disk "path=$CLOUDINIT_ISO,device=cdrom" \
    --os-variant debian12 \
    --network "network=default,model=virtio" \
    --graphics none \
    --console pty,target_type=serial \
    --noautoconsole \
    --quiet

# 4. Wait for the VM to be reachable
echo "[4/7] Waiting for VM to boot and accept SSH..."
VM_IP=""
for i in $(seq 1 60); do
    VM_IP=$(virsh -c qemu:///system domifaddr "$VM_NAME" 2>/dev/null | \
        grep -oP '\d+\.\d+\.\d+\.\d+' | head -1)
    if [[ -n "$VM_IP" ]]; then
        if ssh -o StrictHostKeyChecking=no -o ConnectTimeout=2 \
            "testuser@$VM_IP" "echo ready" 2>/dev/null | grep -q ready; then
            echo "  VM reachable at $VM_IP (after ${i}s)"
            break
        fi
    fi
    sleep 2
done

if [[ -z "$VM_IP" ]]; then
    echo "ERROR: VM did not become reachable within 120 seconds"
    exit 1
fi

SSH_CMD="ssh -o StrictHostKeyChecking=no testuser@$VM_IP"
SCP_CMD="scp -o StrictHostKeyChecking=no"

# 5. Copy package files into the VM
echo "[5/7] Copying node package into VM"
$SSH_CMD "mkdir -p /tmp/node-package"
$SCP_CMD "$PACKAGE_DIR/install-node.sh" "testuser@$VM_IP:/tmp/node-package/"
$SCP_CMD "$PACKAGE_DIR/macksie-core.service" "testuser@$VM_IP:/tmp/node-package/"
$SCP_CMD "$PACKAGE_DIR/macksie-node-unclaimed.service" "testuser@$VM_IP:/tmp/node-package/"
$SCP_CMD "$PACKAGE_DIR/unclaimed-server" "testuser@$VM_IP:/tmp/node-package/"
$SCP_CMD "$PACKAGE_DIR/macksie-node" "testuser@$VM_IP:/tmp/node-package/"
$SCP_CMD "$BINARY_PATH" "testuser@$VM_IP:/tmp/node-package/macksie-core"

# 6. Install and verify
echo "[6/7] Installing node package in VM"
$SSH_CMD "sudo bash /tmp/node-package/install-node.sh --binary /tmp/node-package/macksie-core" 2>&1

echo ""
echo "=== Verifying installation ==="

# Check service is running
$SSH_CMD "systemctl is-active macksie-node-unclaimed" || {
    echo "FAIL: macksie-node-unclaimed not active"
    exit 1
}

# Check health endpoint
HEALTH=$($SSH_CMD "curl -s http://127.0.0.1:7331/health")
echo "Health response: $HEALTH"

if echo "$HEALTH" | grep -q "NODE_UNCLAIMED"; then
    echo "PASS: Health check returns NODE_UNCLAIMED"
else
    echo "FAIL: Health check did not return NODE_UNCLAIMED"
    exit 1
fi

# Check no identity exists
IDENTITY_CHECK=$($SSH_CMD "sudo ls /var/lib/macksie-node/.config/macksie/identity.json 2>&1" || true)
if echo "$IDENTITY_CHECK" | grep -q "No such file"; then
    echo "PASS: No identity.json exists"
else
    echo "FAIL: identity.json exists in VM"
    exit 1
fi

# Check no claimed file
CLAIMED_CHECK=$($SSH_CMD "sudo ls /var/lib/macksie-node/claimed 2>&1" || true)
if echo "$CLAIMED_CHECK" | grep -q "No such file"; then
    echo "PASS: No claimed file exists"
else
    echo "FAIL: claimed file exists in VM"
    exit 1
fi

# Check macksie-core service is inactive
CORE_STATUS=$($SSH_CMD "systemctl is-active macksie-core" 2>&1 || true)
if [[ "$CORE_STATUS" == "inactive" ]]; then
    echo "PASS: macksie-core is inactive (as expected for unclaimed)"
else
    echo "FAIL: macksie-core is not inactive: $CORE_STATUS"
    exit 1
fi

echo ""
echo "=== ALL VM TESTS PASSED ==="
echo ""

# 7. Cleanup happens via trap
echo "[7/7] Test complete — cleaning up VM..."
