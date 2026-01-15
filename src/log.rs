use xana_commons_rs::XanaCommonsLogConfig;

pub fn log_init() {
    XanaCommonsLogConfig::new_default().log_init_trace()
}
