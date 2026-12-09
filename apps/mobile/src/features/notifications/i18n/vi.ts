import type { en } from './en';

export const vi: typeof en = {
  channels: { messages: 'Tin nhắn' },
  prompt: {
    title: 'Đừng bỏ lỡ tin nhắn nào',
    body: 'Bật thông báo để biết khi bạn có tin nhắn mới. Bạn có thể đổi bất cứ lúc nào trong Cài đặt.',
    allow: 'Bật thông báo',
  },
  settings: {
    title: 'Thông báo',
    section: 'Thông báo đẩy',
    types: {
      newMessage: { title: 'Tin nhắn', body: 'Khi ai đó gửi tin nhắn cho bạn.' },
    },
    hint: 'Các lựa chọn này áp dụng trên mọi thiết bị của bạn. Huy hiệu và danh sách trong ứng dụng vẫn luôn được cập nhật.',
    offTitle: 'Thông báo đang tắt trên thiết bị này',
    deniedBody: 'Cho phép thông báo của Boilerplate trong cài đặt điện thoại để nhận thông báo.',
    askBody: 'Cho phép thông báo để biết về tin nhắn mới.',
    turnOn: 'Bật',
    loadError: 'Không tải được cài đặt thông báo.',
    email: {
      section: 'Email',
      title: 'Mẹo, tin tức và ưu đãi',
      body: 'Thỉnh thoảng nhận email từ Boilerplate, tối đa một email mỗi tuần. Hủy đăng ký bất cứ lúc nào. Email về tài khoản và an toàn luôn được gửi.',
    },
  },
};
