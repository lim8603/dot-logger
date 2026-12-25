// rb MODE ARG DIR PRESET CACHE_BYTES : rosbag2 writer (storage path only, no topics); 256-byte CDR std_msgs/String.
#include "rosbag2_cpp/writer.hpp"
#include "rosbag2_cpp/reader.hpp"
#include "rosbag2_cpp/writers/sequential_writer.hpp"
#include "rosbag2_storage/storage_options.hpp"
#include "rosbag2_storage/serialized_bag_message.hpp"
#include "common.h"
#include <fstream>
int main(int c, char** v) {
  std::string preset = v[4]; size_t cache = atoll(v[5]);
  rosbag2_storage::StorageOptions o; o.uri = v[3]; o.storage_id = preset == "sqlite3" ? "sqlite3" : "mcap"; o.max_cache_size = cache;
  if (preset == "crc") { std::string y = std::string(v[3]) + ".yaml"; std::ofstream(y) << "noChunkCRC: false\ncompression: \"None\"\n"; o.storage_config_uri = y; }
  else if (preset != "default" && preset != "sqlite3") o.storage_preset_profile = preset;
  auto w = std::make_unique<rosbag2_cpp::writers::SequentialWriter>();
  w->open(o, {"cdr", "cdr"});
  rosbag2_storage::TopicMetadata t; t.name = "/m"; t.type = "std_msgs/msg/String"; t.serialization_format = "cdr"; w->create_topic(t);
  auto alloc = rcutils_get_default_allocator();
  auto log = [&](std::string_view m) { // one owned message per call, as a subscription hands over
    auto s = std::make_shared<rosbag2_storage::SerializedBagMessage>();
    auto d = new rcutils_uint8_array_t; *d = rcutils_get_zero_initialized_uint8_array(); (void)!rcutils_uint8_array_init(d, 256, &alloc);
    unsigned char h[8] = {0, 1, 0, 0, 248, 0, 0, 0}; memcpy(d->buffer, h, 8); memcpy(d->buffer + 8, m.data(), 247); d->buffer[255] = 0; d->buffer_length = 256;
    s->serialized_data = std::shared_ptr<rcutils_uint8_array_t>(d, [](rcutils_uint8_array_t* p) { (void)!rcutils_uint8_array_fini(p); delete p; });
    s->topic_name = "/m"; s->recv_timestamp = s->send_timestamp = std::chrono::system_clock::now().time_since_epoch().count();
    w->write(s);
  };
  bench(("rosbag2-" + preset + (cache ? "-cache" : "-direct")).c_str(), c, v, log, [&] { w->close(); w.reset(); });
  rosbag2_cpp::Reader r; r.open(v[3]); uint64_t n = 0, bad = 0; while (r.has_next()) { auto m = r.read_next(); n++; bad += m->serialized_data->buffer_length != 256; }
  printf("{\"found\":%lu,\"bad\":%lu}\n", n, bad);
}
