# Terraform configuration for Solana test validator + Yellowstone gRPC
# WARNING: Building Yellowstone gRPC requires more resources than t2.micro provides
# You may need to temporarily use a larger instance for initial setup

terraform {
  required_version = ">= 1.0"
  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 5.0"
    }
  }
}

provider "aws" {
  region = var.aws_region
}

variable "aws_region" {
  description = "AWS region"
  type        = string
  default     = "us-east-1" # Free tier available in all regions
}

variable "instance_type" {
  description = "EC2 instance type (t2.micro for free tier, t3.medium recommended for build)"
  type        = string
  default     = "t3.medium" # t2.micro won't handle cargo build well
}

variable "key_name" {
  description = "Name of the SSH key pair (must be created in AWS first)"
  type        = string
}

variable "my_ip" {
  description = "Your IP address for SSH access (e.g., '1.2.3.4/32')"
  type        = string
}

# Get the latest Ubuntu 22.04 AMI (free tier eligible)
data "aws_ami" "ubuntu" {
  most_recent = true
  owners      = ["099720109477"] # Canonical

  filter {
    name   = "name"
    values = ["ubuntu/images/hvm-ssd/ubuntu-jammy-22.04-amd64-server-*"]
  }

  filter {
    name   = "virtualization-type"
    values = ["hvm"]
  }
}

# VPC (using default VPC to stay in free tier)
data "aws_vpc" "default" {
  default = true
}

# Security Group
resource "aws_security_group" "solana_validator" {
  name        = "solana-validator-sg"
  description = "Security group for Solana test validator with Yellowstone gRPC"
  vpc_id      = data.aws_vpc.default.id

  # SSH access from your IP only
  ingress {
    description = "SSH from my IP"
    from_port   = 22
    to_port     = 22
    protocol    = "tcp"
    cidr_blocks = [var.my_ip]
  }

  # Solana RPC (8899)
  ingress {
    description = "Solana RPC"
    from_port   = 8899
    to_port     = 8899
    protocol    = "tcp"
    cidr_blocks = ["0.0.0.0/0"]
  }

  # Yellowstone gRPC (10000)
  ingress {
    description = "Yellowstone gRPC"
    from_port   = 10000
    to_port     = 10000
    protocol    = "tcp"
    cidr_blocks = ["0.0.0.0/0"]
  }

  # Allow all outbound traffic
  egress {
    from_port   = 0
    to_port     = 0
    protocol    = "-1"
    cidr_blocks = ["0.0.0.0/0"]
  }

  tags = {
    Name = "solana-validator-sg"
  }
}

# User data script for initialization
locals {
  user_data = <<-EOF
    #!/bin/bash
    set -e

    # Log everything
    exec > >(tee /var/log/user-data.log)
    exec 2>&1

    echo "Starting Solana + Yellowstone gRPC setup..."

    # Update system
    apt-get update
    apt-get upgrade -y

    # Install dependencies
    apt-get install -y \
      build-essential \
      pkg-config \
      libssl-dev \
      libudev-dev \
      git \
      curl \
      jq

    # Install Rust (needed for building Yellowstone gRPC)
    su - ubuntu -c 'curl --proto "=https" --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y'
    su - ubuntu -c 'source $HOME/.cargo/env'

    # Install Solana CLI
    su - ubuntu -c 'sh -c "$(curl -sSfL https://release.solana.com/stable/install)"'

    # Add Solana to PATH for ubuntu user
    echo 'export PATH="$HOME/.local/share/solana/install/active_release/bin:$PATH"' >> /home/ubuntu/.bashrc

    # Create directory structure
    su - ubuntu -c 'mkdir -p ~/solana-dev'

    # Clone and build Yellowstone gRPC
    su - ubuntu -c 'cd ~/solana-dev && git clone https://github.com/rpcpool/yellowstone-grpc.git'
    su - ubuntu -c 'cd ~/solana-dev/yellowstone-grpc && git checkout v7.0.0+solana.2.2.20'

    # Build Yellowstone gRPC (this takes a while and uses lots of CPU/RAM)
    echo "Building Yellowstone gRPC... This may take 15-30 minutes"
    su - ubuntu -c 'cd ~/solana-dev/yellowstone-grpc && source $HOME/.cargo/env && cargo build --release'

    # Create Yellowstone gRPC config
    su - ubuntu -c 'cat > ~/solana-dev/yellowstone-grpc/config.json << "CONFIG_EOF"
    {
      "libpath": "target/release/libyellowstone_grpc_geyser.so",
      "log": {
        "level": "info"
      },
      "grpc": {
        "address": "0.0.0.0:10000",
        "max_decoding_message_size": 4194304
      }
    }
    CONFIG_EOF'

    # Create systemd service for Solana test validator
    cat > /etc/systemd/system/solana-test-validator.service << 'SERVICE_EOF'
    [Unit]
    Description=Solana Test Validator with Yellowstone gRPC
    After=network.target

    [Service]
    Type=simple
    User=ubuntu
    WorkingDirectory=/home/ubuntu/solana-dev/yellowstone-grpc
    Environment="PATH=/home/ubuntu/.local/share/solana/install/active_release/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"
    ExecStart=/home/ubuntu/.local/share/solana/install/active_release/bin/solana-test-validator \
      --geyser-plugin-config /home/ubuntu/solana-dev/yellowstone-grpc/config.json \
      --reset \
      --limit-ledger-size 10000
    Restart=always
    RestartSec=10

    [Install]
    WantedBy=multi-user.target
    SERVICE_EOF

    # Set Solana config
    su - ubuntu -c 'source $HOME/.bashrc && solana config set --url http://localhost:8899'

    # Enable and start the service
    systemctl daemon-reload
    systemctl enable solana-test-validator.service
    systemctl start solana-test-validator.service

    echo "Setup complete! Solana test validator should be running."
    echo "Check status with: systemctl status solana-test-validator"
    echo "View logs with: journalctl -u solana-test-validator -f"
  EOF
}

# EC2 Instance
resource "aws_instance" "solana_validator" {
  ami           = data.aws_ami.ubuntu.id
  instance_type = var.instance_type
  key_name      = var.key_name

  vpc_security_group_ids = [aws_security_group.solana_validator.id]

  # Increase root volume size to 30GB (free tier allows up to 30GB)
  root_block_device {
    volume_size = 30
    volume_type = "gp3" # gp3 is generally better than gp2
    encrypted   = true
  }

  user_data = local.user_data

  # Enable detailed monitoring (free for first 10 custom metrics)
  monitoring = true

  tags = {
    Name = "solana-test-validator"
  }

  # Prevent accidental termination
  lifecycle {
    ignore_changes = [ami]
  }
}

# Elastic IP (one is free when associated with a running instance)
resource "aws_eip" "solana_validator" {
  domain   = "vpc"
  instance = aws_instance.solana_validator.id

  tags = {
    Name = "solana-validator-eip"
  }
}

# Outputs
output "instance_id" {
  description = "EC2 instance ID"
  value       = aws_instance.solana_validator.id
}

output "instance_public_ip" {
  description = "Public IP address"
  value       = aws_eip.solana_validator.public_ip
}

output "ssh_command" {
  description = "SSH command to connect"
  value       = "ssh -i ~/.ssh/${var.key_name}.pem ubuntu@${aws_eip.solana_validator.public_ip}"
}

output "rpc_endpoint" {
  description = "Solana RPC endpoint"
  value       = "http://${aws_eip.solana_validator.public_ip}:8899"
}

output "grpc_endpoint" {
  description = "Yellowstone gRPC endpoint"
  value       = "${aws_eip.solana_validator.public_ip}:10000"
}

output "check_status_command" {
  description = "Command to check validator status"
  value       = "ssh -i ~/.ssh/${var.key_name}.pem ubuntu@${aws_eip.solana_validator.public_ip} 'systemctl status solana-test-validator'"
}
