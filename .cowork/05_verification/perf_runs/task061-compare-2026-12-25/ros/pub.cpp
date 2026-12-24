// pub RATE SECONDS : reliable publisher of 256-byte (CDR) strings, paced
#include "rclcpp/rclcpp.hpp"
#include "std_msgs/msg/string.hpp"
#include "common.h"
int main(int c, char** v) { rclcpp::init(c, v); auto n = std::make_shared<rclcpp::Node>("pub"); auto p = n->create_publisher<std_msgs::msg::String>("/m", rclcpp::QoS(1000).reliable());
  double rate = atof(v[1]), sec = atof(v[2]); auto w = Clock::now(); while (!p->get_subscription_count() && Clock::now() - w < std::chrono::seconds(15)) usleep(10000); usleep(500000);
  Payload b; std_msgs::msg::String m; uint64_t N = rate * sec; auto s = Clock::now(); for (uint64_t i = 0; i < N; i++) { while (ns(Clock::now() - s) < i * 1e9 / rate) {} auto x = b.next(i); m.data.assign(x.data(), 247); p->publish(m); }
  double t = ns(Clock::now() - s) / 1e9; sleep(2); printf("{\"rate\":%.0f,\"sent\":%lu,\"publish_s\":%.3f}\n", rate, N, t); rclcpp::shutdown(); }
