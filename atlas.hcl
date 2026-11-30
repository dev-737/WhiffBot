variable "database_url" {
  type    = string
  default = getenv("DATABASE_URL")
}

variable "dev_url" {
  type    = string
  default = getenv("ATLAS_DEV_URL") != "" ? getenv("ATLAS_DEV_URL") : "docker://postgres/18/dev?search_path=public"
}

locals {
  desired_schema = "file://schema"
  migrations     = "file://migrations"
}

lint {
  destructive {
    error = true
  }
  data_depend {
    error = true
  }
  incompatible {
    error = true
  }
}

diff {
  skip {
    drop_schema = true
  }
}

env "local" {
  src = local.desired_schema
  url = var.database_url
  dev = var.dev_url

  migration {
    dir              = local.migrations
    revisions_schema = "public"
  }

  format {
    migrate {
      diff = "{{ sql . \"    \" }}"
    }
  }
}

env "ci" {
  src = local.desired_schema
  dev = var.dev_url

  migration {
    dir              = local.migrations
    revisions_schema = "public"
  }

  lint {
    latest = 1
  }
}

env "production" {
  url = var.database_url
  dev = var.dev_url

  migration {
    dir              = local.migrations
    revisions_schema = "public"
  }
}
